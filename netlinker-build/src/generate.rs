mod encode;
mod enums;
mod names;
mod record;
mod request;
mod shape;

use crate::{
    Error, Unknown,
    generate::{
        names::pascal,
        record::Records,
        request::{Mode, Request},
        shape::unsupported,
    },
    resolve::{Op, Resolved},
    spec::{Extension, Message, Operation, Spec},
};
use proc_macro2::{Ident, Literal};
use quote::quote;

pub(crate) struct Settings<'b> {
    pub(crate) operations: Option<&'b [String]>,
    pub(crate) unknown: Unknown,
}

struct Side<'s> {
    mode: Mode,
    request: Vec<&'s str>,
    reply: Option<Vec<&'s str>>,
}

fn names(x: Option<&Message>) -> Vec<&str> {
    x.iter()
        .flat_map(|x| x.attributes.iter().flatten())
        .map(String::as_str)
        .collect()
}

fn sides<X: Extension>(op: &Operation<X>) -> Vec<Side<'_>> {
    [(Mode::Do, op.r#do.as_ref()), (Mode::Dump, op.dump.as_ref())]
        .into_iter()
        .filter_map(|(mode, x)| {
            x.map(|x| Side {
                mode,
                request: names(x.request.as_ref()),
                reply: x.reply.as_ref().map(|x| names(Some(x))),
            })
        })
        .collect()
}

fn suffixed(op: &str, mode: Option<Mode>, tail: &str) -> Result<Ident, Error> {
    let mode = match mode {
        None => "",
        Some(Mode::Do) => "-do",
        Some(Mode::Dump) => "-dump",
    };

    pascal(&format!("{op}{mode}{tail}"))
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

fn operation<X: Extension>(
    family: &Resolved<'_, X>,
    records: &mut Records,
    requests: &mut Vec<Request>,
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

    let command = op
        .request
        .and_then(|x| u8::try_from(x).ok())
        .ok_or_else(|| unsupported("command outside 0 to 255", place()))?;
    let sides = sides(spec);
    let set = spec.attribute_set.as_deref().and_then(|x| family.set(x));
    let set = || set.ok_or_else(|| unsupported("message without an attribute set", place()));

    let split_reply = matches!(
        sides.as_slice(),
        [Side { reply: Some(a), .. }, Side { reply: Some(b), .. }] if a != b
    );

    let mut replies = vec![];

    for x in &sides {
        let reply = match &x.reply {
            None => None,
            Some(attrs) => {
                let name = suffixed(&spec.name, split_reply.then_some(x.mode), "")?;

                records.add(family, name.clone(), set()?, attrs)?;

                Some(name)
            }
        };

        replies.push(reply);
    }

    let split = matches!(
        (sides.as_slice(), replies.as_slice()),
        ([a, b], [ra, rb]) if a.request != b.request || ra != rb
    );

    for (x, reply) in sides.iter().zip(replies) {
        if !split && x.mode == Mode::Dump && sides.len() == 2 {
            continue;
        }

        let fields = match x.request.is_empty() {
            true => vec![],
            false => records.fields(family, set()?, &x.request, &mut vec![])?,
        };

        records.encodable(&fields);

        requests.push(Request {
            name: suffixed(&spec.name, split.then_some(x.mode), "-request")?,
            set: spec
                .attribute_set
                .clone()
                .unwrap_or_else(|| spec.name.clone()),
            fields,
            reply,
            command,
            modes: match split {
                true => vec![x.mode],
                false => sides.iter().map(|x| x.mode).collect(),
            },
        });
    }

    Ok(())
}

pub(crate) fn generate<X: Extension>(
    spec: &Spec<X>,
    settings: &Settings<'_>,
) -> Result<String, Error> {
    let family = Resolved::new(spec)?;
    let mut records = Records::default();
    let mut requests = vec![];

    for op in chosen(&family, settings.operations)? {
        operation(&family, &mut records, &mut requests, op)?;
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
    let requests = requests.iter().map(|x| x.emit(&records, &marker));
    let records = records.emit(settings.unknown);

    let file = quote! {
        pub enum #marker {}

        impl ::netlinker::Family for #marker {
            const NAME: &'static str = #name;
            const VERSION: u8 = #version;
        }

        #(#enums)*
        #records
        #(#requests)*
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
