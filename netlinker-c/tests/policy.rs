use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};

#[test]
fn a_subset_of_a_subset_has_the_names_of_the_first_set() {
    let text = "
name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
  - { name: inner, subset-of: tiny, attributes: [ { name: id } ] }
  - { name: outer, subset-of: inner, attributes: [ { name: id } ] }
operations:
  list:
    - { name: get, doc: Get., attribute-set: outer, do: { request: { attributes: [ id ] } } }
";

    let source = Source::parse("tiny.yaml", text).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}

#[test]
fn a_spec_that_the_uapi_header_refuses_gives_a_policy_header() {
    let text = "
name: tiny
doc: A tiny family.
definitions:
  - { name: perm, type: flags, entries: [ read ], render-max: true }
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }
";

    let source = Source::parse("tiny.yaml", text).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}

#[test]
fn the_policy_header_of_the_sample() {
    let source = Source::parse("specs/sample.yaml", include_str!("sample.yaml")).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}
