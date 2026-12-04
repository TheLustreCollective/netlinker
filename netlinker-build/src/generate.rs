mod enums;
mod names;
mod record;
mod shape;

use crate::{
    Error, Unknown,
    generate::{names::pascal, record::Records, shape::unsupported},
    resolve::{Op, Resolved},
    spec::{Extension, Spec, SubOperation},
};
use proc_macro2::Literal;
use quote::quote;

pub(crate) struct Settings<'b> {
    pub(crate) operations: Option<&'b [String]>,
    pub(crate) unknown: Unknown,
}

fn reply(x: Option<&SubOperation>) -> Option<Vec<&str>> {
    let attrs = x?.reply.as_ref()?.attributes.iter().flatten();

    Some(attrs.map(String::as_str).collect())
}

fn chosen<'r, 's, X: Extension>(
    family: &'r Resolved<'s, X>,
    operations: Option<&[String]>,
) -> Result<Vec<&'r Op<'s, X>>, Error> {
    match operations {
        None => Ok(family.operations().collect()),
        Some(xs) => xs
            .iter()
            .map(|x| {
                family.operation(x).ok_or_else(|| Error::Reference {
                    place: "operations".to_owned(),
                    kind: "operation",
                    name: x.clone(),
                })
            })
            .collect(),
    }
}

fn replies<X: Extension>(
    family: &Resolved<'_, X>,
    records: &mut Records,
    op: &Op<'_, X>,
) -> Result<(), Error> {
    let spec = op.spec;
    let place = || format!("operation `{}`", spec.name);

    if spec.notify.is_some() || spec.event.is_some() {
        return Err(unsupported("notification", place()));
    }

    if spec.fixed_header.is_some() || family.spec.operations.fixed_header.is_some() {
        return Err(unsupported("fixed-header", place()));
    }

    let (r#do, dump) = (reply(spec.r#do.as_ref()), reply(spec.dump.as_ref()));
    let split = matches!((&r#do, &dump), (Some(a), Some(b)) if a != b);

    for (mode, attrs) in [("do", r#do), ("dump", dump)] {
        let Some(attrs) = attrs else { continue };

        let set = spec
            .attribute_set
            .as_deref()
            .and_then(|x| family.set(x))
            .ok_or_else(|| unsupported("reply without an attribute set", place()))?;

        let name = match split {
            true => pascal(&format!("{}-{mode}", spec.name))?,
            false => pascal(&spec.name)?,
        };

        records.add(family, name, set, &attrs)?;
    }

    Ok(())
}

pub(crate) fn generate<X: Extension>(
    spec: &Spec<X>,
    settings: &Settings<'_>,
) -> Result<String, Error> {
    let family = Resolved::new(spec)?;
    let mut records = Records::default();

    for op in chosen(&family, settings.operations)? {
        replies(&family, &mut records, op)?;
    }

    let enums = records
        .enums
        .iter()
        .map(|(def, wires)| {
            let def = family.definition(def).ok_or_else(|| Error::Reference {
                place: "enums".to_owned(),
                kind: "definition",
                name: def.clone(),
            })?;

            enums::emit(def, wires)
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let marker = pascal(&spec.name)?;
    let name = &spec.name;
    let version = Literal::u8_unsuffixed(spec.version.unwrap_or(1));
    let records = records.emit(settings.unknown);

    let file = quote! {
        pub enum #marker {}

        impl ::netlinker::Family for #marker {
            const NAME: &'static str = #name;
            const VERSION: u8 = #version;
        }

        #(#enums)*
        #records
    };

    syn::parse2(file)
        .map(|x| prettyplease::unparse(&x))
        .map_err(|e| Error::Syntax {
            message: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use crate::{Error, configure, spec::Spec};
    use test_case::test_case;

    const SPEC: &str = r#"
name: sample
doc: A sample family.
attribute-sets:
  - name: top
    attributes:
      - { name: id, type: u32 }
      - { name: inner, type: nest, nested-attributes: inner }
  - name: inner
    attributes:
      - { name: x, type: u32 }
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: top
      do:
        reply:
          attributes: [id, inner]
    - name: other
      doc: Other.
      attribute-set: top
      do:
        reply:
          attributes: [id]
"#;

    fn generate(from: &str, to: &str, operations: &[&str]) -> Result<String, Error> {
        let spec: Spec = SPEC.replacen(from, to, 1).parse().unwrap();

        configure()
            .operations(operations.iter().copied())
            .generate(&spec)
    }

    #[test_case("{ name: x, type: u32 }", "{ name: x, type: bitfield32 }", "attribute `inner.x`: bitfield32 is not supported" ; "bitfield32")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: indexed-array }", "attribute `inner.x`: indexed-array is not supported" ; "indexed array")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: nest-type-value }", "attribute `inner.x`: nest-type-value is not supported" ; "nest type value")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: binary, struct: s }", "attribute `inner.x`: struct binary is not supported" ; "struct binary")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: u32, byte-order: little-endian }", "attribute `inner.x`: byte-order little-endian is not supported" ; "little endian")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: nest, nested-attributes: top }", "attribute set `top`: recursive nest is not supported" ; "recursive nest")]
    #[test_case("      do:\n", "      fixed-header: hdr\n      do:\n", "operation `get`: fixed-header is not supported" ; "fixed header")]
    #[test_case("      do:\n", "      notify: other\n      do:\n", "operation `get`: notification is not supported" ; "notification")]
    fn an_unsupported_construct_that_an_operation_reaches_is_an_error(
        from: &str,
        to: &str,
        message: &str,
    ) {
        assert_eq!(
            generate(from, to, &["get"]).unwrap_err().to_string(),
            message
        );
    }

    #[test]
    fn a_field_name_that_the_decoder_uses_is_an_error() {
        let spec: Spec = SPEC.replace("id", "payload").parse().unwrap();

        assert_eq!(
            configure().generate(&spec).unwrap_err().to_string(),
            "`payload` names two different things in the output"
        );
    }

    #[test]
    fn an_unsupported_construct_that_no_chosen_operation_reaches_is_no_error() {
        let x = generate(
            "{ name: x, type: u32 }",
            "{ name: x, type: bitfield32 }",
            &["other"],
        );

        assert!(x.is_ok());
    }

    #[test]
    fn an_operation_that_the_spec_does_not_have_is_an_error() {
        assert_eq!(
            generate("", "", &["put"]).unwrap_err().to_string(),
            "operations: no operation `put`"
        );
    }
}
