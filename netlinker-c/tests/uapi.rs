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

fn path_line(path: &str) -> String {
    configure()
        .generate(
            &Source::parse(path, SAMPLE).expect("a valid spec"),
            Output::Uapi,
        )
        .expect("a header")
        .lines()
        .nth(1)
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_start_mark_of_a_comment_in_the_spec_path_is_escaped() {
    assert_snapshot!(path_line("specs/*/sample.yaml"));
}

#[test]
fn overlapping_comment_marks_in_the_spec_path_leave_no_mark() {
    let x: Vec<String> = ["/*/", "*/*", "/**/", "//*", "**/"]
        .into_iter()
        .map(|path| {
            path_line(path)
                .strip_prefix("/* Generated from ")
                .and_then(|x| x.strip_suffix(" by netlinker-c. Do not edit. */"))
                .unwrap_or_default()
                .to_owned()
        })
        .collect();

    assert_eq!(x, ["/ * /", "* / *", "/ ** /", "// *", "** /"]);
}

#[test]
fn a_backslash_and_a_trigraph_in_the_spec_path_stay_as_they_are() {
    assert_eq!(
        path_line("specs*\\/??/sample.yaml"),
        "/* Generated from specs*\\/??/sample.yaml by netlinker-c. Do not edit. */"
    );
}

#[test]
fn the_start_mark_of_a_comment_in_a_doc_string_is_escaped() {
    let text = "
name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
operations:
  enum-name: tiny-cmds
  list:
    - name: get
      doc: >-
        Get the id of a /* tiny */ object; a wrapped line can start /*x, end
        with x/* or hold */* and /**/ and still no mark is made.
      attribute-set: tiny
      do: { request: { attributes: [ id ] } }
";

    let x = configure()
        .kernel_doc(true)
        .generate(&source(text), Output::Uapi)
        .unwrap();

    let comment: Vec<&str> = x
        .lines()
        .skip_while(|x| !x.contains("@TINY_CMD_GET:"))
        .take_while(|x| *x != " */")
        .collect();

    assert_snapshot!(comment.join("\n"));
}

#[test]
fn the_uapi_header_with_an_event_between_two_requests() {
    let x = configure()
        .generate(&source(include_str!("event.yaml")), Output::Uapi)
        .unwrap();

    assert_snapshot!(x);
}
