mod encode;
mod enums;
mod names;
mod record;
mod request;
mod rules;
mod shape;

pub(crate) use crate::generate::rules::Setting;
use crate::{
    Error, Unknown,
    generate::{
        names::pascal,
        record::Records,
        request::{Mode, Request},
        rules::Rules,
        shape::unsupported,
    },
    resolve::{Op, Resolved},
    spec::{Extension, Message, Operation, Spec},
};
use proc_macro2::{Ident, Literal};
use quote::{format_ident, quote};

pub(crate) struct Settings<'b> {
    pub(crate) operations: Option<&'b [String]>,
    pub(crate) unknown: Unknown,
    pub(crate) rules: &'b [(String, Setting)],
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

fn suffixed(base: &Ident, mode: Option<Mode>, tail: &str) -> Ident {
    let mode = match mode {
        None => "",
        Some(Mode::Do) => "Do",
        Some(Mode::Dump) => "Dump",
    };

    format_ident!("{base}{mode}{tail}")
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
    records: &mut Records<'_>,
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
    let item = records.rules.item(&spec.name, false);
    let base = item.rename.map_or_else(|| pascal(&spec.name), Ok)?;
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
                let name = suffixed(&base, split_reply.then_some(x.mode), "");

                records.add(family, name.clone(), &spec.name, set()?, attrs)?;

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
            false => records.fields(family, set()?, &x.request, &[&spec.name], &mut vec![])?,
        };

        records.encodable(&fields);

        requests.push(Request {
            name: suffixed(&base, split.then_some(x.mode), "Request"),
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
            attrs: item.attrs.clone(),
        });
    }

    Ok(())
}

pub(crate) fn generate<X: Extension>(
    spec: &Spec<X>,
    settings: &Settings<'_>,
) -> Result<String, Error> {
    let family = Resolved::new(spec)?;
    let rules = Rules::new(settings.rules)?;
    let mut records = Records::new(&rules);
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

            enums::emit(&rules, def, wires)
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let marker = rules.family().map_or_else(|| pascal(&spec.name), Ok)?;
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

    rules.unused()?;

    syn::parse2(file)
        .map(|x| prettyplease::unparse(&x))
        .map_err(|e| Error::Syntax {
            message: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use crate::{Builder, Error, configure, spec::Spec};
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

    fn tuned(builder: Builder) -> String {
        let spec: Spec = SPEC.parse().unwrap();

        builder
            .generate(&spec)
            .map_or_else(|e| e.to_string(), |_| "ok".to_owned())
    }

    #[test_case(configure().rename("put", "Put"), "setting `put`: the path matches nothing in the output" ; "an unknown item")]
    #[test_case(configure().rename("top.y", "y"), "setting `top.y`: the path matches nothing in the output" ; "an unknown attribute")]
    #[test_case(configure().optional("other.inner"), "setting `other.inner`: the path matches nothing in the output" ; "an attribute that the operation does not carry")]
    #[test_case(configure().extern_path("get", "x::Get"), "setting `get`: the path matches nothing in the output" ; "an extern path on an operation")]
    #[test_case(configure().rename("a.b.c", "x"), "setting `a.b.c`: a path is `.`, `<set|op>` or `<set|op>.<attribute>`" ; "too many parts")]
    #[test_case(configure().rename(".x", "x"), "setting `.x`: a path is `.`, `<set|op>` or `<set|op>.<attribute>`" ; "an empty item")]
    #[test_case(configure().rename("", "x"), "setting ``: a path is `.`, `<set|op>` or `<set|op>.<attribute>`" ; "an empty path")]
    #[test_case(configure().rename("get", "no name"), "setting `get`: the new name is not a Rust identifier" ; "a bad name")]
    #[test_case(configure().field_type("top.id", "u32 u32"), "setting `top.id`: the value is not a Rust type" ; "a bad type")]
    #[test_case(configure().field_type("get", "u32"), "setting `get`: this setting needs a `<set|op>.<attribute>` path" ; "a field type on an item")]
    #[test_case(configure().type_attribute("top.id", "#[derive(Eq)]"), "setting `top.id`: this setting needs a `.` or `<set|op>` path" ; "a type attribute on a field")]
    #[test_case(configure().extern_path(".", "x"), "setting `.`: this setting needs the path of a definition" ; "an extern path on the family")]
    #[test_case(configure().field_attribute("top.id", "derive(Eq)"), "setting `top.id`: the value is not an outer attribute such as `#[derive(Eq)]`" ; "a bad attribute")]
    #[test_case(configure().field_type("top.inner", "u32"), "setting `top.inner`: field_type needs an integer attribute" ; "a field type on a nest")]
    #[test_case(configure().optional("get.id").rename("get", "Fetch").rename("inner.x", "y").type_attribute(".", "#[derive(Eq)]"), "ok" ; "settings that match")]
    fn a_setting_is_checked_against_the_output(builder: Builder, message: &str) {
        assert_eq!(tuned(builder), message);
    }

    #[test]
    fn a_renamed_item_and_field_reach_the_output() {
        let spec: Spec = SPEC.parse().unwrap();
        let x = configure()
            .operations(["get"])
            .rename("get", "Fetch")
            .rename("inner", "Core")
            .rename("top.id", "key")
            .optional("get.id")
            .generate(&spec)
            .unwrap();

        assert!(x.contains("pub struct Fetch {"));
        assert!(x.contains("pub key: ::core::option::Option<u32>,"));
        assert!(x.contains("pub inner: Core,"));
        assert!(x.contains("key: key.optional(),"));
    }
}
