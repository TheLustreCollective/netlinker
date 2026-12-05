use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};

#[test]
fn the_policy_header_of_the_sample() {
    let source = Source::parse("specs/sample.yaml", include_str!("sample.yaml")).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}
