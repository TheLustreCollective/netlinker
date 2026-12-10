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

fn policy_header() -> Builder {
    configure().policy_header("relay_nl_policy.h")
}

fn guarded(builder: Builder) -> Builder {
    builder
        .split_ops_guard("HAVE_GENL_SPLIT_OPS")
        .validate_guard("HAVE_GENL_VALIDATE")
}

#[test]
fn the_family_header_with_a_policy_header() {
    assert_snapshot!(output(&policy_header(), Output::Family));
}

#[test]
fn the_family_header_with_a_policy_header_and_a_split_ops_guard() {
    assert_snapshot!(output(&guarded(policy_header()), Output::Family));
}

fn paragraphs(text: &str) -> Vec<Vec<&str>> {
    let code: Vec<_> = text
        .lines()
        .filter(|l| !l.starts_with("#include"))
        .filter(|l| !l.contains("_NL_POLICY_H") && !l.contains("_NL_FAMILY_H"))
        .filter(|l| !l.starts_with("/* SPDX") && !l.starts_with("/* Generated from"))
        .collect();

    code.split(|l| l.is_empty())
        .filter(|x| !x.is_empty())
        .map(<[&str]>::to_vec)
        .collect()
}

#[test_case(configure(), policy_header() ; "the default table")]
#[test_case(guarded(configure()), guarded(policy_header()) ; "the split ops guard")]
fn the_policy_header_and_the_family_header_that_includes_it_are_the_family_header_with_the_copy(
    copied: Builder,
    included: Builder,
) {
    let policy = output(&included, Output::Policy);
    let family = output(&included, Output::Family);

    let joined: Vec<_> = paragraphs(&policy)
        .into_iter()
        .chain(paragraphs(&family))
        .collect();

    assert_eq!(joined, paragraphs(&output(&copied, Output::Family)));
}

#[test]
fn the_family_header_includes_the_policy_header_after_the_uapi_header_and_before_the_reply_header()
{
    let text = output(
        &policy_header().reply_header("relay_nl_reply.h"),
        Output::Family,
    );

    let includes: Vec<_> = text
        .lines()
        .filter(|l| l.starts_with("#include <") && l.contains("relay"))
        .take(3)
        .collect();

    assert_eq!(
        includes,
        [
            "#include <linux/relay.h>",
            "#include <relay_nl_policy.h>",
            "#include <relay_nl_reply.h>"
        ]
    );
}

#[test]
fn a_policy_header_with_split_ops_is_refused() {
    let x = spec::generate(
        &configure()
            .policy_header("ledger_nl_policy.h")
            .split_ops(true),
        "specs/ledger.yaml",
        include_str!("split.yaml"),
        Output::Family,
    )
    .map_err(|e| e.to_string());

    assert_eq!(
        x,
        Err(
            "the operation table: `split_ops` with the `policy_header` setting is not supported"
                .to_owned()
        )
    );
}

#[test]
fn a_policy_header_path_that_adds_a_line_of_c_is_refused() {
    let x = spec::generate(
        &configure().policy_header("x.h>\nint x;"),
        "specs/relay.yaml",
        include_str!("kernel.yaml"),
        Output::Family,
    )
    .map_err(|e| e.to_string());

    assert_eq!(
        x,
        Err("the `policy_header` setting gives the header `x.h>\nint x;`, but only a plain relative path of letters, digits and `. / _ -` is accepted".to_owned())
    );
}
