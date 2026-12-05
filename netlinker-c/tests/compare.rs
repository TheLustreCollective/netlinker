use netlinker_c::{Error, Output, Source, compare, configure};
use test_case::test_case;

#[test_case("a\nb\n", "a\nb\n", "None" ; "the same text")]
#[test_case("a\nb\n", "a\nc\n", "line 2: the committed file has \"b\", the generator gives \"c\"" ; "a changed line")]
#[test_case("a\n", "a\nb\n", "line 2: the committed file has \"\", the generator gives \"b\"" ; "a new line")]
#[test_case("a\n", "a", "line 2: the committed file has \"\", the generator gives the end of the file" ; "a last newline")]
fn compare_gives_the_first_line_that_differs(committed: &str, generated: &str, outcome: &str) {
    assert_eq!(
        compare(committed, generated).map_or_else(|| "None".to_owned(), |x| x.to_string()),
        outcome
    );
}

#[test]
fn write_names_a_path_that_it_cannot_write() {
    let source = Source::parse("tests/sample.yaml", include_str!("sample.yaml")).unwrap();
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("none/sample.h");

    let x = configure().write(&source, Output::Uapi, &path);

    assert!(matches!(x, Err(Error::Io { path: p, .. }) if p == path.display().to_string()));
}
