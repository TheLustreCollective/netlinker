use netlinker_c::{Error, Output, Source, configure};
use test_case::test_case;

const TINY: &str = "# SPDX-License-Identifier: MIT
name: tiny
doc: A tiny family.
definitions:
  - { name: perm, type: flags, entries: [ read ] }
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
      - { name: name, type: string }
  - name: get
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id, name ] } } }
";

fn generate(text: &str, x: Output) -> Result<String, Error> {
    configure().generate(&Source::parse("tiny.yaml", text)?, x)
}

fn uapi(text: &str) -> Result<String, Error> {
    generate(text, Output::Uapi)
}

#[test_case("doc: A tiny family.", "doc: A tiny family.\nprotocol: genetlink-c", "the protocol level is `genetlink-c`, but only `genetlink` is accepted" ; "another protocol level")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nversion: 2", "the spec: `version` is not part of the plain `genetlink` level" ; "a key of another level")]
#[test_case("{ name: name, type: string }", "{ name: name, type: string, value: 5 }", "attribute set `tiny`: `name` has the value 5, but the plain `genetlink` level gives it 2" ; "a value that makes a gap")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, value: 0 }", "attribute set `tiny`: `id` has the value 0, but the plain `genetlink` level gives it 1" ; "a value of 0")]
#[test_case("{ name: name, type: string }", "{ name: name }", "attribute `tiny.name`: the attribute has no type" ; "an attribute with no type")]
#[test_case("name: tiny", "name: 9tiny", "the spec: `9tiny` cannot be part of a C identifier" ; "a name that is no C identifier")]
#[test_case("entries: [ read ]", "entries: [ read ], render-max: true", "definition `perm`: `render-max` on flags is not supported" ; "a construct that the generator does not support")]
#[test_case("entries: [ read ]", "entries: [ { name: read, value: 31 } ]", "definition `perm`: a flag bit is 31, outside 0..=30" ; "a flag bit out of range")]
fn a_spec_that_the_generator_refuses_names_the_place(from: &str, to: &str, message: &str) {
    assert_eq!(
        uapi(&TINY.replacen(from, to, 1)).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case("{ name: name, type: string }", "{ name: name, type: string, checks: { min: 1 } }", "attribute `tiny.name`: the check `min` does not apply to this attribute type" ; "a check of another type")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { max: 70000 } }", "attribute `tiny.id`: max is 70000, outside 0..=32767" ; "a check out of range")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { max: u32-max } }", "attribute `tiny.id`: no integer constant `u32-max`" ; "a check that names no constant")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: indexed-array, sub-type: u32 }", "attribute `tiny.id`: this attribute type in a policy is not supported" ; "a type that a policy does not support")]
#[test_case("{ name: name, type: string }", "{ name: name, type: nest, nested-attributes: tiny }", "attribute set `tiny` nests itself" ; "a set that nests itself")]
#[test_case("{ name: name, type: string }", "{ name: name, type: nest, nested-attributes: get }", "two policies have the name `tiny_get_nl_policy`" ; "two policies with one name")]
fn a_request_that_the_policy_refuses_names_the_place(from: &str, to: &str, message: &str) {
    assert_eq!(
        generate(&TINY.replacen(from, to, 1), Output::Policy).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_spec_that_does_not_parse_is_a_spec_error() {
    assert!(matches!(
        uapi(&TINY.replace("name: tiny", "name: [tiny")),
        Err(Error::Spec(_))
    ));
}

#[test_case(TINY, "GPL-2.0", "the SPDX line of the spec is `MIT`, but `GPL-2.0` is required" ; "another licence")]
#[test_case(&TINY.replacen("# SPDX-License-Identifier: MIT\n", "", 1), "MIT", "the spec has no SPDX line, but `MIT` is required" ; "no licence")]
fn a_required_licence_is_the_spdx_line_of_the_spec(text: &str, required: &str, message: &str) {
    let x = configure().licence(required).generate(
        &Source::parse("tiny.yaml", text).expect("a valid spec"),
        Output::Uapi,
    );

    assert_eq!(x.map_err(|e| e.to_string()), Err(message.to_owned()));
}

#[test]
fn a_spec_that_cannot_be_read_names_its_path() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("none.yaml");

    assert!(
        matches!(Source::read(&path), Err(Error::Io { path: x, .. }) if x == path.display().to_string())
    );
}
