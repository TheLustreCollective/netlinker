mod spec;

use insta::assert_snapshot;
use netlinker_c::{Builder, Output, Source, configure};
use test_case::test_case;

fn output(builder: &Builder, x: Output) -> String {
    spec::generate(builder, "specs/relay.yaml", include_str!("kernel.yaml"), x).expect("a header")
}

#[test]
fn the_family_header_of_the_sample() {
    assert_snapshot!(output(&configure(), Output::Family));
}

#[test]
fn the_family_header_with_both_guards() {
    let x = output(
        &configure()
            .validate_guard("HAVE_GENL_VALIDATE")
            .resv_start_op_guard("HAVE_GENL_RESV_START_OP"),
        Output::Family,
    );

    assert_snapshot!(x);
}

#[test]
fn the_family_header_with_parallel_ops() {
    assert_snapshot!(output(&configure().parallel_ops(true), Output::Family));
}

#[test]
fn the_family_header_with_netnsok() {
    assert_snapshot!(output(&configure().netnsok(true), Output::Family));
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
        spec::generate(&configure(), "specs/watch.yaml", text, Output::Family).unwrap()
    };

    let event = include_str!("event.yaml");

    let grouped = event.replacen("      event:\n", "      mcgrp: watch\n      event:\n", 1);

    assert_eq!(header(&grouped), header(event));
}

fn split(builder: &Builder) -> String {
    spec::generate(
        builder,
        "specs/ledger.yaml",
        include_str!("split.yaml"),
        Output::Family,
    )
    .expect("a header")
}

#[test]
fn the_family_header_with_split_ops() {
    assert_snapshot!(split(&configure().split_ops(true)));
}

#[test]
fn the_family_header_with_a_split_ops_guard() {
    assert_snapshot!(output(
        &configure()
            .split_ops_guard("HAVE_GENL_SPLIT_OPS")
            .validate_guard("HAVE_GENL_VALIDATE"),
        Output::Family
    ));
}

#[test]
fn split_ops_false_gives_the_header_of_the_default() {
    assert_eq!(
        output(
            &configure().split_ops_guard("X").split_ops(false),
            Output::Family
        ),
        output(&configure(), Output::Family)
    );
}

#[test]
fn split_ops_leave_the_policy_header_alone() {
    assert_eq!(
        output(&configure().split_ops(true), Output::Policy),
        output(&configure(), Output::Policy)
    );
}
