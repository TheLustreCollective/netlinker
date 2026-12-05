use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};

const SAMPLE: &str = include_str!("sample.yaml");

fn source(text: &str) -> Source {
    Source::parse("specs/sample.yaml", text).expect("a valid spec")
}

#[test]
fn the_uapi_header_of_the_sample() {
    let x = configure().generate(&source(SAMPLE), Output::Uapi).unwrap();

    assert_snapshot!(x);
}

#[test]
fn the_uapi_header_of_the_sample_with_kernel_doc() {
    let x = configure()
        .kernel_doc(true)
        .generate(&source(SAMPLE), Output::Uapi)
        .unwrap();

    assert_snapshot!(x);
}

#[test]
fn a_named_command_enum_and_a_header_path() {
    let text = "
name: tiny
doc: A tiny family.
uapi-header: linux/tiny_nl.h
attribute-sets:
  - name: tiny
    enum-name: tiny-attrs
    attributes:
      - { name: id, type: u32 }
operations:
  name-prefix: tiny-msg-
  enum-name: tiny-msgs
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }
";

    let x = configure()
        .kernel_doc(true)
        .generate(&source(text), Output::Uapi)
        .unwrap();

    assert_snapshot!(x);
}

#[test]
fn the_end_mark_of_a_comment_in_the_spec_path_is_escaped() {
    let x = configure()
        .generate(
            &Source::parse("specs*/sample.yaml", SAMPLE).expect("a valid spec"),
            Output::Uapi,
        )
        .unwrap();

    assert_snapshot!(x.lines().nth(1).unwrap_or_default());
}
