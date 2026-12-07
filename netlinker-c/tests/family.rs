use insta::assert_snapshot;
use netlinker_c::{Builder, Output, Source, configure};
use test_case::test_case;

fn output(builder: &Builder, x: Output) -> String {
    let source =
        Source::parse("specs/relay.yaml", include_str!("kernel.yaml")).expect("a valid spec");

    builder.generate(&source, x).expect("a header")
}

fn generate(builder: &Builder) -> String {
    output(builder, Output::Family)
}

#[test]
fn the_family_header_of_the_sample() {
    assert_snapshot!(generate(&configure()));
}

#[test]
fn the_family_header_with_both_guards() {
    let x = generate(
        &configure()
            .validate_guard("HAVE_GENL_VALIDATE")
            .resv_start_op_guard("HAVE_GENL_RESV_START_OP"),
    );

    assert_snapshot!(x);
}

#[test]
fn the_family_header_with_parallel_ops() {
    assert_snapshot!(generate(&configure().parallel_ops(true)));
}

#[test]
fn the_family_header_with_netnsok() {
    assert_snapshot!(generate(&configure().netnsok(true)));
}

#[test_case("uapi/", Output::Policy, "#include <uapi/linux/relay.h>" ; "the policy header")]
#[test_case("uapi/", Output::Family, "#include <uapi/linux/relay.h>" ; "the family header")]
#[test_case("uapi/", Output::User, "#include <linux/relay.h>" ; "the user header has no prefix")]
#[test_case("kernel-", Output::Family, "#include <kernel-linux/relay.h>" ; "a prefix with no slash is joined as written")]
fn the_kernel_include_prefix_is_written_before_the_uapi_include(
    prefix: &str,
    x: Output,
    line: &str,
) {
    let text = output(&configure().kernel_include_prefix(prefix), x);

    let includes: Vec<_> = text.lines().filter(|l| l.ends_with("relay.h>")).collect();

    assert_eq!(includes, [line]);
}

#[test]
fn the_kernel_include_prefix_does_not_change_the_uapi_guard() {
    let text = output(&configure().kernel_include_prefix("uapi/"), Output::Uapi);

    assert!(text.lines().any(|l| l == "#ifndef _UAPI_LINUX_RELAY_H"));
}

#[test]
fn the_family_header_has_no_entry_for_an_event() {
    let source =
        Source::parse("specs/watch.yaml", include_str!("event.yaml")).expect("a valid spec");

    assert_snapshot!(configure().generate(&source, Output::Family).unwrap());
}

#[test]
fn the_family_header_of_an_event_with_a_multicast_group_is_the_header_of_the_event() {
    let header = |text: &str| {
        configure()
            .generate(
                &Source::parse("specs/watch.yaml", text).expect("a valid spec"),
                Output::Family,
            )
            .unwrap()
    };

    let event = include_str!("event.yaml");

    let grouped = event.replacen("      event:\n", "      mcgrp: watch\n      event:\n", 1);

    assert_eq!(header(&grouped), header(event));
}
