use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};
use test_case::test_case;

#[test]
fn the_user_header_of_the_reader() {
    let source = Source::parse("specs/reader.yaml", include_str!("reader.yaml")).unwrap();

    assert_snapshot!(configure().generate(&source, Output::User).unwrap());
}

#[test]
fn the_user_header_names_each_entry_of_a_sparse_enum_and_of_an_enum_with_one_entry() {
    let source = Source::parse("specs/names.yaml", include_str!("names.yaml")).unwrap();

    assert_snapshot!(configure().generate(&source, Output::User).unwrap());
}

#[test]
fn the_user_header_of_a_family_with_an_event() {
    let source = Source::parse("specs/watch.yaml", include_str!("event.yaml")).unwrap();

    assert_snapshot!(configure().generate(&source, Output::User).unwrap());
}

#[test]
fn the_user_header_with_one_operation_of_sized_reads() {
    let source = Source::parse("specs/sized.yaml", include_str!("sized.yaml")).unwrap();

    assert_snapshot!(
        configure()
            .sized_reads(["list"])
            .generate(&source, Output::User)
            .unwrap()
    );
}

#[test_case("sized", include_str!("sized.yaml"), &["missing"], "the `sized_reads` setting: no operation `missing`" ; "a name that is no operation")]
#[test_case("sized", include_str!("sized.yaml"), &["reset"], "operation `reset`: the `sized_reads` setting on an operation with no reply is not supported" ; "a do with no reply")]
#[test_case("watch", include_str!("event.yaml"), &["begin"], "operation `begin`: the `sized_reads` setting on an operation with no reply is not supported" ; "an event")]
#[test_case("watch", include_str!("event.yaml"), &["scan"], "operation `scan`: the `sized_reads` setting on an operation with no reply is not supported" ; "a dump with no reply")]
#[test_case("sized", include_str!("sized.yaml"), &["list", "scan", "list"], "the `sized_reads` setting: operation `list` occurs more than once" ; "a name given twice")]
fn a_sized_reads_setting_that_names_no_reader_is_refused(
    family: &str,
    spec: &str,
    names: &[&str],
    message: &str,
) {
    let x = Source::parse(format!("specs/{family}.yaml"), spec).and_then(|source| {
        configure()
            .sized_reads(names.iter().copied())
            .generate(&source, Output::User)
    });

    assert_eq!(x.map_err(|e| e.to_string()), Err(message.to_owned()));
}
