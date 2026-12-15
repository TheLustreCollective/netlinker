mod client;
mod encode;
mod enums;
mod family;
mod names;
mod record;
mod request;
mod rules;
mod shape;

pub(crate) use crate::generate::rules::{Setting, Side, Sides};
use crate::{
    Error, Unknown, Visibility,
    generate::{
        names::{Taken, pascal},
        record::Records,
        request::{Mode, Request},
        rules::Rules,
        shape::unsupported,
    },
    resolve::{Kind, Op, Resolved, Set},
    spec::{Extension, Message, Operation, Spec},
};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

pub(crate) struct Settings<'b> {
    pub(crate) operations: Option<&'b [String]>,
    pub(crate) client: bool,
    pub(crate) server: bool,
    pub(crate) unknown: Unknown,
    pub(crate) visibility: Visibility,
    pub(crate) rules: &'b [(String, Setting)],
}

fn visibility(x: Visibility) -> TokenStream {
    match x {
        Visibility::Public => quote!(pub),
        Visibility::Crate => quote!(pub(crate)),
    }
}

struct Part<'s> {
    mode: Mode,
    request: Vec<&'s str>,
    reply: Option<Vec<&'s str>>,
}

impl Part<'_> {
    fn replied(&self) -> bool {
        self.reply.as_ref().is_some_and(|x| !x.is_empty())
    }
}

fn names(x: Option<&Message>) -> Vec<&str> {
    x.iter()
        .flat_map(|x| x.attributes.iter().flatten())
        .map(String::as_str)
        .collect()
}

fn parts<X: Extension>(op: &Operation<X>) -> Vec<Part<'_>> {
    [(Mode::Do, op.r#do.as_ref()), (Mode::Dump, op.dump.as_ref())]
        .into_iter()
        .filter_map(|(mode, x)| {
            x.map(|x| Part {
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
        None => Ok(family
            .operations()
            .filter(|x| {
                matches!(
                    (x.kind(), &x.spec.event),
                    (Kind::Call, None) | (Kind::Event, _)
                )
            })
            .collect()),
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

fn place<X: Extension>(x: &Operation<X>) -> String {
    format!("operation `{}`", x.name)
}

fn byte<X: Extension>(spec: &Operation<X>, x: Option<u16>) -> Result<u8, Error> {
    x.and_then(|x| u8::try_from(x).ok())
        .ok_or_else(|| unsupported("command outside 0 to 255", place(spec)))
}

fn command<X: Extension>(family: &Resolved<'_, X>, op: &Op<'_, X>) -> Result<u8, Error> {
    let spec = op.spec;

    if spec.fixed_header.is_some() || family.spec.operations.fixed_header.is_some() {
        return Err(unsupported("fixed-header", place(spec)));
    }

    byte(spec, op.request)
}

struct Context<'r, 's, X: Extension> {
    family: &'r Resolved<'s, X>,
    spec: &'s Operation<X>,
    command: u8,
    base: Ident,
    set: Option<&'r Set<'s, X>>,
    attrs: Vec<TokenStream>,
}

impl<'r, 's, X: Extension> Context<'r, 's, X> {
    fn set(&self) -> Result<&'r Set<'s, X>, Error> {
        self.set
            .ok_or_else(|| unsupported("message without an attribute set", place(self.spec)))
    }
}

fn replies<X: Extension>(
    cx: &Context<'_, '_, X>,
    records: &mut Records<'_>,
    parts: &[Part<'_>],
    server: bool,
) -> Result<Vec<Option<Ident>>, Error> {
    let split = matches!(
        parts,
        [Part { reply: Some(a), .. }, Part { reply: Some(b), .. }] if a != b
    );

    parts
        .iter()
        .map(|x| match &x.reply {
            None => Ok(None),
            Some(attrs) => {
                let name = suffixed(&cx.base, split.then_some(x.mode), "");

                records.add(cx.family, name.clone(), &cx.spec.name, cx.set()?, attrs)?;

                if server {
                    records.encodable_record(&name);
                }

                Ok(Some(name))
            }
        })
        .collect()
}

fn split_requests(parts: &[Part<'_>], replies: &[Option<Ident>]) -> bool {
    matches!(
        (parts, replies),
        ([a, b], [ra, rb]) if a.request != b.request || ra != rb
    )
}

fn requests<X: Extension>(
    cx: &Context<'_, '_, X>,
    records: &mut Records<'_>,
    parts: &[Part<'_>],
    replies: Vec<Option<Ident>>,
) -> Result<Vec<Request>, Error> {
    let split = split_requests(parts, &replies);
    let events = cx.family.operations().any(|x| x.kind() == Kind::Event);
    let ack = events || !parts.iter().any(|x| x.mode == Mode::Do && x.replied());

    parts
        .iter()
        .zip(replies)
        .filter(|(x, _)| split || x.mode != Mode::Dump || parts.len() != 2)
        .map(|(x, reply)| {
            let fields = match x.request.is_empty() {
                true => vec![],
                false => records.fields(
                    cx.family,
                    cx.set()?,
                    &x.request,
                    Some((&cx.spec.name, Side::Request)),
                    &mut vec![],
                )?,
            };

            records.encodable(&fields);

            Ok(Request {
                name: suffixed(&cx.base, split.then_some(x.mode), "Request"),
                operation: cx.spec.name.clone(),
                set: cx
                    .spec
                    .attribute_set
                    .clone()
                    .unwrap_or_else(|| cx.spec.name.clone()),
                fields,
                reply,
                command: cx.command,
                modes: match split {
                    true => vec![x.mode],
                    false => parts.iter().map(|x| x.mode).collect(),
                },
                ack,
                attrs: cx.attrs.clone(),
            })
        })
        .collect()
}

fn operation<X: Extension>(
    family: &Resolved<'_, X>,
    records: &mut Records<'_>,
    op: &Op<'_, X>,
    server: bool,
) -> Result<Vec<Request>, Error> {
    let spec = op.spec;

    match (op.kind(), &spec.event) {
        (Kind::Call, None) => {}
        (Kind::Call, Some(_)) => return Err(unsupported("event", place(spec))),
        (Kind::Event, _) => return Ok(vec![]),
        (Kind::Notification, _) => return Err(unsupported("notification", place(spec))),
    }

    let item = records.rules.item(&spec.name, false);

    let cx = Context {
        family,
        spec,
        command: command(family, op)?,
        base: item.rename.map_or_else(|| pascal(&spec.name), Ok)?,
        set: spec.attribute_set.as_deref().and_then(|x| family.set(x)),
        attrs: item.attrs,
    };

    let parts = parts(spec);
    let replies = replies(&cx, records, &parts, server)?;

    requests(&cx, records, &parts, replies)
}

pub(crate) fn generate<X: Extension>(
    spec: &Spec<X>,
    settings: &Settings<'_>,
) -> Result<String, Error> {
    let family = Resolved::new(spec)?;
    let rules = Rules::new(settings.rules)?;
    let mut records = Records::new(&rules);
    let mut requests = vec![];
    let vis = visibility(settings.visibility);

    for op in chosen(&family, settings.operations)? {
        requests.extend(operation(&family, &mut records, op, settings.server)?);
    }

    let (enum_names, enums): (Vec<_>, Vec<_>) = records
        .enums
        .iter()
        .map(|(def, wires)| {
            let def = family.definition(def).ok_or_else(|| Error::Reference {
                place: "enums".to_owned(),
                kind: "definition",
                name: def.clone(),
            })?;

            enums::emit(&rules, def, wires, &vis)
        })
        .collect::<Result<Vec<_>, Error>>()?
        .into_iter()
        .unzip();

    let marker = rules.family().map_or_else(|| pascal(&spec.name), Ok)?;
    let impl_family = family::emit(&family, &marker)?;
    let client = settings.client.then(|| format_ident!("{marker}Client"));

    let methods = client
        .as_ref()
        .map(|x| client::emit(&records, x, &requests, &vis))
        .transpose()?;

    let mut taken = Taken::default();

    for x in [&marker]
        .into_iter()
        .chain(&enum_names)
        .chain(records.names())
        .chain(requests.iter().map(|x| &x.name))
        .chain(&client)
    {
        taken.claim(x)?;
    }

    let requests = requests.iter().map(|x| x.emit(&records, &marker, &vis));
    let records = records.emit(settings.unknown, &vis);

    let file = quote! {
        #vis enum #marker {}

        #impl_family

        #(#enums)*
        #records
        #(#requests)*
        #methods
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
    use crate::{Builder, Error, Visibility, configure, spec::Spec};
    use test_case::test_case;

    const SPEC: &str = r#"
name: sample
doc: A sample family.
attribute-sets:
  - name: top
    attributes:
      - { name: id, type: u32 }
      - { name: inner, type: nest, nested-attributes: inner }
      - { name: on, type: flag }
  - name: inner
    attributes:
      - { name: x, type: u32 }
mcast-groups:
  list:
    - name: watch
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: top
      do:
        request:
          attributes: [id]
        reply:
          attributes: [id, inner, on]
    - name: other
      doc: Other.
      attribute-set: top
      do:
        reply:
          attributes: [id]
    - name: changed
      doc: Changed.
      notify: get
      mcgrp: watch
    - name: gone
      doc: Gone.
      attribute-set: top
      event:
        attributes: [id]
      mcgrp: watch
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
    #[test_case("{ name: x, type: u32 }", "{ name: x }", "attribute `inner.x`: attribute without a type is not supported" ; "no type")]
    #[test_case("{ name: id, type: u32 }", "{ name: id, type: unused }", "attribute `top.id`: unused attribute in a message is not supported" ; "unused")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: nest }", "attribute `inner.x`: nest without nested-attributes is not supported" ; "nest without a set")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: uint, byte-order: big-endian }", "attribute `inner.x`: byte-order on uint or sint is not supported" ; "big endian uint")]
    #[test_case("{ name: x, type: u32 }", "{ name: x, type: sint, byte-order: big-endian }", "attribute `inner.x`: byte-order on uint or sint is not supported" ; "big endian sint")]
    #[test_case("{ name: on, type: flag }", "{ name: on, type: flag, multi-attr: true }", "attribute `top.on`: multi-attr flag is not supported" ; "multi attr flag")]
    #[test_case("      do:\n", "      fixed-header: hdr\n      do:\n", "operation `get`: fixed-header is not supported" ; "fixed header")]
    #[test_case("      attribute-set: top\n      do:\n        request:\n          attributes: [id]\n        reply:\n          attributes: [id, inner, on]\n", "      do:\n        reply: {}\n", "operation `get`: message without an attribute set is not supported" ; "a reply without an attribute set")]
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

    #[test_case("{ name: on, type: string }", "attr.str()" ; "a string")]
    #[test_case("{ name: on, type: string, checks: { unterminated-ok: true } }", "attr.str_unterminated_ok()" ; "a string with unterminated ok")]
    fn the_reader_of_a_string_follows_its_unterminated_ok_check(to: &str, reader: &str) {
        let x = generate("{ name: on, type: flag }", to, &["get"]).unwrap();

        assert!(x.contains(&format!("on.put({reader})")), "{x}");
    }

    #[test]
    fn a_pad_attribute_has_no_field() {
        let x = generate(
            "{ name: on, type: flag }",
            "{ name: on, type: pad }",
            &["get"],
        )
        .unwrap();

        assert!(!x.contains("pub on:"));
    }

    #[test]
    fn an_operation_that_the_spec_does_not_have_is_an_error() {
        assert_eq!(
            generate("", "", &["put"]).unwrap_err().to_string(),
            "operations: no operation `put`"
        );
    }

    #[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, value: 16384 }", "attribute set `top`: attribute `id` has the value 16384, above the largest value, 16383" ; "an attribute at 16384")]
    #[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, value: 16383 }", "attribute set `top`: attribute `inner` has no value and comes after the largest value, 16383" ; "an attribute after 16383")]
    #[test_case("{ name: on, type: flag }", "{ name: on, type: flag, value: 16383 }", "true" ; "the last attribute at 16383")]
    fn only_an_attribute_that_needs_a_number_above_16383_is_an_error(
        from: &str,
        to: &str,
        outcome: &str,
    ) {
        assert_eq!(
            generate(from, to, &["get"])
                .map_or_else(|e| e.to_string(), |x| x.contains(" 16383 =>").to_string()),
            outcome
        );
    }

    #[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, value: 0 }", "attribute `top.id`: the number 0 is only for an unused or pad attribute" ; "a u32 at 0")]
    #[test_case("{ name: on, type: flag }", "{ name: on, type: flag, value: 0 }", "attribute `top.on`: the number 0 is only for an unused or pad attribute" ; "a flag at 0")]
    #[test_case("{ name: id, type: u32 }", "{ name: unspec, type: unused, value: 0 }\n      - { name: id, type: u32 }", "ok" ; "an unused attribute at 0")]
    #[test_case("{ name: id, type: u32 }", "{ name: pad, type: pad, value: 0 }\n      - { name: id, type: u32 }", "ok" ; "a pad attribute at 0")]
    fn only_an_unused_or_pad_attribute_has_the_number_0(from: &str, to: &str, outcome: &str) {
        assert_eq!(
            generate(from, to, &["get"]).map_or_else(|e| e.to_string(), |_| "ok".to_owned()),
            outcome
        );
    }

    #[test_case("{ name: on, type: flag }", "{ name: on, type: flag, value: 1 }", "attribute set `top`: attributes `id` and `on` have the same number, 1" ; "a given value that repeats a count")]
    #[test_case("{ name: on, type: flag }", "{ name: on, type: flag, value: 7 }\n      - { name: off, type: flag, value: 7 }", "attribute set `top`: attributes `on` and `off` have the same number, 7" ; "two equal given values")]
    #[test_case("{ name: id, type: u32 }\n      - { name: inner, type: nest, nested-attributes: inner }", "{ name: id, type: u32, value: 2 }\n      - { name: inner, type: nest, nested-attributes: inner, value: 1 }", "attribute set `top`: attributes `id` and `on` have the same number, 2" ; "a count that reaches a given value")]
    #[test_case("{ name: id, type: u32 }", "{ name: unspec, type: unused, value: 0 }\n      - { name: pad, type: pad, value: 0 }\n      - { name: id, type: u32 }", "ok" ; "an unused and a pad attribute at 0")]
    fn two_attributes_of_one_set_with_the_same_number_are_an_error(
        from: &str,
        to: &str,
        outcome: &str,
    ) {
        assert_eq!(
            generate(from, to, &["get"]).map_or_else(|e| e.to_string(), |_| "ok".to_owned()),
            outcome
        );
    }

    fn with_enum(def: &str, edits: &[(&str, &str)], builder: Builder) -> String {
        let definitions = format!(
            "definitions:\n  - {{ name: {def}, type: enum, entries: [red] }}\nattribute-sets:\n"
        );

        let enumed = format!("{{ name: x, type: u32, enum: {def} }}");

        let spec: Spec = edits
            .iter()
            .fold(
                SPEC.replacen("attribute-sets:\n", &definitions, 1)
                    .replacen("{ name: x, type: u32 }", &enumed, 1),
                |x, (from, to)| x.replacen(from, to, 1),
            )
            .parse()
            .unwrap();

        builder
            .generate(&spec)
            .map_or_else(|e| e.to_string(), |_| "ok".to_owned())
    }

    const TWIN: &[(&str, &str)] = &[
        ("- name: other", "- name: get-"),
        (
            "attributes: [id]\n    - name: changed",
            "attributes: [id, inner, on]\n    - name: changed",
        ),
    ];

    #[test_case("hue", &[], configure(), "ok" ; "no shared name")]
    #[test_case("color", &[("- name: other", "- name: color")], configure(), "`Color` names two different things in the output" ; "a record and an enum")]
    #[test_case("hue", &[("- name: other", "- name: get-request")], configure(), "`GetRequest` names two different things in the output" ; "a record and a request type")]
    #[test_case("get-request", &[], configure(), "`GetRequest` names two different things in the output" ; "an enum and a request type")]
    #[test_case("hue", TWIN, configure().build_client(false), "`GetRequest` names two different things in the output" ; "two request types")]
    #[test_case("hue", &[("- name: other", "- name: sample")], configure(), "`Sample` names two different things in the output" ; "the family and a record")]
    #[test_case("sample", &[], configure(), "`Sample` names two different things in the output" ; "the family and an enum")]
    #[test_case("hue", &[], configure().rename(".", "GetRequest"), "`GetRequest` names two different things in the output" ; "the family and a request type")]
    #[test_case("sample-client", &[], configure(), "`SampleClient` names two different things in the output" ; "an enum and the client")]
    #[test_case("hue", &[], configure().rename("other", "GetRequest"), "`GetRequest` names two different things in the output" ; "a rename that makes a shared name")]
    #[test_case("hue", &[("- name: other", "- name: get-request")], configure().rename("get-request", "Fetch"), "ok" ; "a rename that removes a shared name")]
    fn two_generated_types_with_one_name_are_an_error(
        def: &str,
        edits: &[(&str, &str)],
        builder: Builder,
        message: &str,
    ) {
        assert_eq!(with_enum(def, edits, builder), message);
    }

    #[test_case("u8", "255", "ok" ; "u8 at its top")]
    #[test_case("u8", "256", "definition `hue`: `Red` = 256 in u8: enum value wider than its attribute is not supported" ; "u8 over its top")]
    #[test_case("u16", "65536", "definition `hue`: `Red` = 65536 in u16: enum value wider than its attribute is not supported" ; "u16 over its top")]
    #[test_case("u32", "4294967296", "definition `hue`: `Red` = 4294967296 in u32: enum value wider than its attribute is not supported" ; "u32 over its top")]
    #[test_case("u64", "-1", "definition `hue`: `Red` = -1 in u64: enum value wider than its attribute is not supported" ; "u64 below zero")]
    #[test_case("uint", "-1", "definition `hue`: `Red` = -1 in u64: enum value wider than its attribute is not supported" ; "uint below zero")]
    #[test_case("s8", "-128", "ok" ; "s8 at its bottom")]
    #[test_case("s8", "128", "definition `hue`: `Red` = 128 in i8: enum value wider than its attribute is not supported" ; "s8 over its top")]
    #[test_case("s16", "-32769", "definition `hue`: `Red` = -32769 in i16: enum value wider than its attribute is not supported" ; "s16 below its bottom")]
    #[test_case("s32", "2147483648", "definition `hue`: `Red` = 2147483648 in i32: enum value wider than its attribute is not supported" ; "s32 over its top")]
    #[test_case("s64", "-9223372036854775808", "ok" ; "s64 at its bottom")]
    #[test_case("sint", "-9223372036854775808", "ok" ; "sint at its bottom")]
    fn an_enum_value_must_fit_the_wire_type_of_its_attribute(
        r#type: &str,
        value: &str,
        message: &str,
    ) {
        let r#type = format!("type: {type}, enum");
        let entries = format!("entries: [{{ name: red, value: {value} }}]");

        let edits = [
            ("type: u32, enum", r#type.as_str()),
            ("entries: [red]", entries.as_str()),
        ];

        assert_eq!(with_enum("hue", &edits, configure()), message);
    }

    #[test_case("entries: [red]", "value-start: base, entries: [red]", "definition `hue`: value-start by name is not supported" ; "a value start by name")]
    #[test_case("entries: [red]", "entries: ['9']", "`9` cannot be a Rust identifier" ; "an entry name that is no identifier")]
    #[test_case("entries: [red]", "entries: [{ name: red, value: 9223372036854775807 }, blue]", "definition `hue`: entry `blue` has no value and comes after the largest value, 9223372036854775807" ; "an entry after the largest integer")]
    fn an_enum_that_has_no_rust_form_is_an_error(from: &str, to: &str, message: &str) {
        assert_eq!(with_enum("hue", &[(from, to)], configure()), message);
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
    #[test_case(configure(), "ok" ; "the default")]
    #[test_case(configure().operations(["changed"]), "operation `changed`: notification is not supported" ; "a named notification")]
    #[test_case(configure().operations(["gone"]), "ok" ; "a named event with a multicast group")]
    #[test_case(configure().optional_request("other.id"), "setting `other.id`: the attribute is in no request of the operation in the output" ; "a request side that does not carry the attribute")]
    #[test_case(configure().optional_reply("other.inner"), "setting `other.inner`: the attribute is in no reply of the operation in the output" ; "a reply side that does not carry the attribute")]
    #[test_case(configure().optional_request("top.id"), "setting `top.id`: a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies" ; "a request side on a set path")]
    #[test_case(configure().optional_reply("inner.x"), "setting `inner.x`: a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies" ; "a reply side on a nested set path")]
    #[test_case(configure().optional_reply("get.on"), "setting `get.on`: optional needs an attribute that is not a flag or multi-attr" ; "a reply side on a flag")]
    #[test_case(configure().optional_request("get"), "setting `get`: this setting needs a `<set|op>.<attribute>` path" ; "a request side on an item")]
    #[test_case(configure().optional("get.id").rename("get", "Fetch").rename("inner.x", "y").type_attribute(".", "#[derive(Eq)]"), "ok" ; "settings that match")]
    fn a_setting_is_checked_against_the_output(builder: Builder, message: &str) {
        assert_eq!(tuned(builder), message);
    }

    const GONE: &str = "      event:\n        attributes: [id]\n      mcgrp: watch\n";

    #[test_case("      event: {}\n", &["get", "gone"], "ok" ; "a named event")]
    #[test_case("      event: {}\n      mcgrp: watch\n", &["get", "gone"], "ok" ; "a named event with a multicast group")]
    #[test_case("      event: {}\n      do:\n        request:\n          attributes: [id]\n", &["gone"], "operation `gone`: event is not supported" ; "a named event with a do")]
    #[test_case("      event: {}\n      dump:\n        request:\n          attributes: [id]\n", &["gone"], "operation `gone`: event is not supported" ; "a named event with a dump")]
    #[test_case("      event: {}\n      notify: get\n", &["gone"], "operation `gone`: notification is not supported" ; "a named event with a notification")]
    #[test_case("      event:\n        attributes: [id]\n", &["get", "gone"], "ok" ; "a named event with attributes")]
    fn an_event_operation_is_accepted_and_each_other_event_is_refused(
        to: &str,
        operations: &[&str],
        outcome: &str,
    ) {
        assert_eq!(
            generate(GONE, to, operations).map_or_else(|e| e.to_string(), |_| "ok".to_owned()),
            outcome
        );
    }

    #[test_case("      event: {}\n" ; "with no attributes")]
    #[test_case("      event:\n        attributes: [id]\n" ; "with attributes")]
    #[test_case("      event: {}\n      mcgrp: watch\n" ; "with a multicast group")]
    fn the_family_gives_the_command_of_an_event_operation(to: &str) {
        let x = generate(GONE, to, &["get"]).unwrap();

        assert!(x.contains("const EVENTS: &'static [u8] = &[4];"));
    }

    #[test]
    fn the_family_gives_the_commands_of_two_event_operations_in_list_order() {
        let to = "      event: {}\n      value: 9\n    - name: begin\n      doc: Begin.\n      event: {}\n      value: 6\n";

        let x = generate(GONE, to, &["get"]).unwrap();

        assert!(x.contains("const EVENTS: &'static [u8] = &[9, 6];"));
    }

    #[test]
    fn an_event_operation_with_a_command_above_255_is_an_error_when_it_is_not_selected() {
        assert_eq!(
            generate(GONE, "      event: {}\n      value: 256\n", &["get"])
                .unwrap_err()
                .to_string(),
            "operation `gone`: command outside 0 to 255 is not supported"
        );
    }

    #[test_case("      event: {}\n      do:\n        request:\n          attributes: [id]\n" ; "with a do")]
    #[test_case("      event: {}\n      dump:\n        request:\n          attributes: [id]\n" ; "with a dump")]
    fn the_family_gives_no_command_of_an_event_with_a_do_or_a_dump(to: &str) {
        let x = generate(GONE, to, &["get"]).unwrap();

        assert!(!x.contains("const EVENTS"));
    }

    #[test_case("      event: {}\n      do:\n        request:\n          attributes: [id]\n" ; "an event with a do")]
    #[test_case("      event: {}\n      dump:\n        request:\n          attributes: [id]\n" ; "an event with a dump")]
    #[test_case("      notify: get\n" ; "a notification")]
    fn the_default_operations_skip_an_operation_that_is_not_supported(to: &str) {
        let spec: Spec = SPEC.replacen(GONE, to, 1).parse().unwrap();

        assert_eq!(
            methods(&configure().generate(&spec).unwrap()),
            ["get", "other"]
        );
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

        let lines = [
            "pub struct Fetch {",
            "pub key: ::core::option::Option<u32>,",
            "pub inner: Core,",
            "key: key.optional(),",
        ];

        assert_eq!(lines.map(|line| x.contains(line)), [true; 4]);
    }

    fn reply_encoders(builder: Builder) -> [bool; 3] {
        let spec: Spec = SPEC.parse().unwrap();
        let x = builder.operations(["get"]).generate(&spec).unwrap();

        ["Get", "Inner", "GetRequest"]
            .map(|name| x.contains(&format!("impl ::netlinker::Encode for {name} {{")))
    }

    #[test]
    fn only_the_requests_encode_by_default() {
        assert_eq!(reply_encoders(configure()), [false, false, true]);
    }

    #[test]
    fn build_server_true_adds_the_reply_encoders() {
        assert_eq!(
            reply_encoders(configure().build_server(true)),
            [true, true, true]
        );
    }

    const DUMP: &str = "        reply:\n          attributes: [id, inner, on]\n";

    fn with_dump(other: &str) -> Spec {
        SPEC.replacen(DUMP, &format!("{DUMP}      dump:\n{DUMP}"), 1)
            .replacen("- name: other", &format!("- name: {other}"), 1)
            .parse()
            .unwrap()
    }

    fn methods(x: &str) -> Vec<&str> {
        x.lines()
            .filter_map(|x| x.trim().strip_prefix("pub async fn "))
            .filter_map(|x| x.split(['(', '<']).next())
            .collect()
    }

    #[test]
    fn the_client_has_one_method_for_each_operation_and_mode_and_none_for_events() {
        let x = configure().generate(&with_dump("other")).unwrap();

        assert_eq!(methods(&x), ["get", "get_dump", "other"]);
    }

    #[test]
    fn a_method_name_that_another_operation_has_is_an_error() {
        assert_eq!(
            configure()
                .generate(&with_dump("get-dump"))
                .unwrap_err()
                .to_string(),
            "`get_dump` names two different things in the output"
        );
    }

    const SPLIT: &str = "      dump:\n        reply:\n          attributes: [id]\n";

    fn edited(edits: &[(&str, &str)]) -> String {
        let spec: Spec = edits
            .iter()
            .fold(SPEC.to_owned(), |x, (from, to)| x.replacen(from, to, 1))
            .parse()
            .unwrap();

        configure()
            .generate(&spec)
            .map_or_else(|e| e.to_string(), |_| "ok".to_owned())
    }

    #[test_case(&[("- name: get\n", "- name: g-et\n"), ("notify: get", "notify: g-et"), ("- name: other", "- name: g--et")], "`GEt`" ; "a run of dashes")]
    #[test_case(&[("- name: other", "- name: new")], "`new`" ; "an operation new")]
    #[test_case(&[(DUMP, &format!("{DUMP}{SPLIT}")), ("- name: other", "- name: get-do")], "`GetDo`" ; "an operation with the name of a split reply")]
    #[test_case(&[("- name: other", "- name: inner")], "`Inner`" ; "an operation with the name of a nested set")]
    fn two_names_that_meet_in_the_output_are_an_error(edits: &[(&str, &str)], name: &str) {
        assert_eq!(
            edited(edits),
            format!("{name} names two different things in the output")
        );
    }

    #[test]
    fn a_rename_changes_the_types_of_a_method_and_keeps_its_name() {
        let spec: Spec = SPEC.parse().unwrap();

        let x = configure()
            .operations(["get"])
            .rename("get", "Fetch")
            .generate(&spec)
            .unwrap();

        assert!(x.contains("pub async fn get(\n        &mut self,\n        request: &FetchRequest,\n    ) -> ::core::result::Result<Fetch, ::netlinker::Error> {"));
    }

    #[test]
    fn build_client_false_leaves_the_client_out() {
        let spec: Spec = SPEC.parse().unwrap();
        let x = configure().build_client(false).generate(&spec).unwrap();

        assert!(!x.contains("SampleClient"));
    }

    #[test]
    fn crate_visibility_reaches_each_item_field_and_method() {
        let spec: Spec = SPEC
            .replacen(
                "attribute-sets:\n",
                "definitions:\n  - { name: hue, type: enum, entries: [red] }\nattribute-sets:\n",
                1,
            )
            .replacen(
                "{ name: x, type: u32 }",
                "{ name: x, type: u32, enum: hue }",
                1,
            )
            .parse()
            .unwrap();

        let x = configure()
            .operations(["get"])
            .visibility(Visibility::Crate)
            .generate(&spec)
            .unwrap();

        let heads: Vec<_> = x
            .lines()
            .map(str::trim)
            .filter(|x| x.starts_with("pub"))
            .collect();

        assert_eq!(
            heads,
            [
                "pub(crate) enum Sample {}",
                "pub(crate) enum Hue {",
                "pub(crate) const fn name(self) -> &'static str {",
                "pub(crate) struct Inner {",
                "pub(crate) x: Hue,",
                "pub(crate) struct Get {",
                "pub(crate) id: u32,",
                "pub(crate) inner: Inner,",
                "pub(crate) on: bool,",
                "pub(crate) struct GetRequest {",
                "pub(crate) id: u32,",
                "pub(crate) struct SampleClient<'c, T> {",
                "pub(crate) fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {",
                "pub(crate) async fn get(",
            ]
        );
    }

    fn with_client_record(builder: Builder) -> String {
        let spec: Spec = SPEC
            .replacen("- name: other", "- name: sample-client", 1)
            .parse()
            .unwrap();

        builder
            .generate(&spec)
            .map_or_else(|e| e.to_string(), |_| "ok".to_owned())
    }

    #[test_case(configure(), "`SampleClient` names two different things in the output" ; "a record with the client name")]
    #[test_case(configure().rename("sample-client", "Other"), "ok" ; "a renamed record")]
    #[test_case(configure().build_client(false), "ok" ; "no client")]
    fn the_client_name_is_checked_against_the_record_names(builder: Builder, message: &str) {
        assert_eq!(with_client_record(builder), message);
    }

    fn id_type<'x>(x: &'x str, item: &str) -> Option<&'x str> {
        x.split(&format!("pub struct {item} {{"))
            .nth(1)?
            .lines()
            .find_map(|x| x.trim().strip_prefix("pub id: "))
    }

    const SOME: &str = "::core::option::Option<u32>,";

    #[test_case(configure().optional("get.id"), SOME, SOME ; "both sides")]
    #[test_case(configure().optional_request("get.id"), SOME, "u32," ; "the request side")]
    #[test_case(configure().optional_reply("get.id"), "u32,", SOME ; "the reply side")]
    #[test_case(configure().optional("get.id").optional_request("get.id"), SOME, SOME ; "both sides and the request side")]
    fn an_optional_setting_reaches_its_sides(builder: Builder, request: &str, reply: &str) {
        let spec: Spec = SPEC.parse().unwrap();
        let x = builder.operations(["get"]).generate(&spec).unwrap();

        assert_eq!(
            (id_type(&x, "GetRequest"), id_type(&x, "Get")),
            (Some(request), Some(reply))
        );
    }
}
