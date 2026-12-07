use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};

#[test]
fn the_user_header_of_the_reader() {
    let source = Source::parse("specs/reader.yaml", include_str!("reader.yaml")).unwrap();

    assert_snapshot!(configure().generate(&source, Output::User).unwrap());
}

#[test]
fn the_user_header_of_a_family_with_an_event() {
    let source = Source::parse("specs/watch.yaml", include_str!("event.yaml")).unwrap();

    assert_snapshot!(configure().generate(&source, Output::User).unwrap());
}
