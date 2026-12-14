use netlinker_build::settings::{C, Records};
use netlinker_c::{Builder, Error, Output, Source, configure, from_settings};
use netlinker_fixtures::{keys, scratch, setters};
use std::{collections::BTreeSet, fs, path::PathBuf};
use test_case::test_case;

const STOCK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reply/stock.yaml");

const SETTINGS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/reply/stock.settings.yaml"
);

const EVERY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/reply/every.settings.yaml"
);

fn stock() -> Builder {
    [
        "optionals.weight",
        "optionals.note",
        "optionals.extra",
        "optionals.parent",
        "owner.alias",
        "route.wire",
        "route.hops",
        "counter.limit",
    ]
    .into_iter()
    .fold(configure(), Builder::optional)
    .one_of("route")
    .reply_header("stock_nl_reply.h")
}

fn every() -> Builder {
    stock()
        .optional_request("get.id")
        .optional_reply("get.name")
        .push("lists.tag")
        .push_values("counters.counter")
        .partial("get.tag")
        .license("MIT")
        .validate_guard("HAVE_VALIDATE")
        .resv_start_op_guard("HAVE_RESV_START_OP")
        .split_ops_guard("HAVE_GENL_SPLIT_OPS")
        .runtime_header("lib/netlinker.h")
        .kernel_include_prefix("uapi/")
        .kernel_doc(true)
        .parallel_ops(true)
        .netnsok(true)
        .policy_header("stock_nl_policy.h")
        .sized_reads(["get"])
}

fn settings(name: &str, text: &str) -> PathBuf {
    let x = scratch(env!("CARGO_TARGET_TMPDIR"), name);

    fs::copy(STOCK, x.join("stock.yaml")).expect("a copied spec");

    fs::write(x.join("stock.settings.yaml"), text).expect("a written settings file");

    x.join("stock.settings.yaml")
}

#[test]
fn each_setter_of_the_builder_has_a_key() {
    let keys: BTreeSet<String> = keys::<Records>()
        .into_iter()
        .chain(keys::<C>())
        .flatten()
        .filter(|x| x != "outputs")
        .collect();

    assert_eq!(keys, setters(include_str!("../src/builder.rs")));
}

#[test_case(SETTINGS, &stock(), "settings-stock" ; "stock")]
#[test_case(EVERY, &every(), "settings-every" ; "every key")]
fn a_settings_file_gives_the_output_of_the_equal_builder_calls(
    file: &str,
    builder: &Builder,
    name: &str,
) {
    let root = scratch(
        env!("CARGO_TARGET_TMPDIR"),
        &format!("{name}-{}", std::process::id()),
    );

    from_settings(file)
        .expect("a valid settings file")
        .write(&root)
        .expect("written outputs");

    let source = Source::parse(
        "stock.yaml",
        &fs::read_to_string(STOCK).expect("the stock spec"),
    )
    .expect("a valid stock spec");

    let expected = [
        ("stock.h", builder.generate(&source, Output::Uapi)),
        (
            "stock_nl_policy.h",
            builder.generate(&source, Output::Policy),
        ),
        (
            "stock_nl_family.h",
            builder.generate(&source, Output::Family),
        ),
        ("stock_nl_reply.h", builder.generate(&source, Output::Reply)),
        ("stock_nl_user.h", builder.generate(&source, Output::User)),
        ("netlinker.h", builder.runtime()),
    ]
    .map(|(name, x)| (name, x.expect("an output")));

    let written = expected.clone().map(|(name, _)| {
        (
            name,
            fs::read_to_string(root.join(name)).expect("a written output"),
        )
    });

    assert_eq!(written, expected);
}

#[test]
fn an_unknown_key_is_an_error_of_the_settings_file() {
    let x = settings(
        "settings-c-unknown",
        "spec: stock.yaml\nc:\n  reply-headers: x.h\n",
    );

    assert!(matches!(
        from_settings(&x),
        Err(Error::Spec(netlinker_build::Error::Settings { file, .. })) if file == x.display().to_string()
    ));
}

#[test]
fn split_ops_gives_the_family_header_of_the_builder_call() {
    let x = settings(
        "settings-c-split-ops",
        "spec: stock.yaml\nc:\n  split-ops: true\n  outputs:\n    family: stock_nl_family.h\n",
    );

    from_settings(&x)
        .expect("a valid settings file")
        .write(x.parent().expect("a directory"))
        .expect("a written family header");

    let source = Source::parse(
        "stock.yaml",
        &fs::read_to_string(STOCK).expect("the stock spec"),
    )
    .expect("a valid stock spec");

    assert_eq!(
        fs::read_to_string(x.with_file_name("stock_nl_family.h")).expect("the family header"),
        configure()
            .split_ops(true)
            .generate(&source, Output::Family)
            .expect("a family header")
    );
}

#[test]
fn split_ops_and_its_guard_in_one_settings_file_are_an_error() {
    let x = settings(
        "settings-c-split-both",
        "spec: stock.yaml\nc:\n  split-ops: true\n  split-ops-guard: HAVE_GENL_SPLIT_OPS\n",
    );

    assert!(matches!(
        from_settings(&x),
        Err(Error::Settings { file, source })
            if file == x.display().to_string() && matches!(*source, Error::SplitOps)
    ));
}

#[test]
fn a_policy_header_with_no_policy_output_is_an_error_of_the_settings_file() {
    let x = settings(
        "settings-c-policy-output",
        "spec: stock.yaml\nc:\n  policy-header: stock_nl_policy.h\n  outputs:\n    family: stock_nl_family.h\n",
    );

    assert!(matches!(
        from_settings(&x),
        Err(Error::Settings { file, source })
            if file == x.display().to_string() && matches!(*source, Error::PolicyOutput)
    ));
}

#[test]
fn a_spec_that_does_not_exist_names_the_settings_file_and_the_spec() {
    let x = settings("settings-c-no-spec", "spec: none.yaml\n");

    assert!(matches!(
        from_settings(&x),
        Err(Error::Settings { file, source })
            if file == x.display().to_string()
                && matches!(&*source, Error::Io { path, .. } if *path == x.with_file_name("none.yaml").display().to_string())
    ));
}

#[test_case("c:\n  reply-header: stock_nl_reply.h\n  push: [lists.nothing]\n  outputs:\n    reply: stock_nl_reply.h\n", "setting `lists.nothing`: no attribute `nothing`" ; "a path that names no attribute")]
#[test_case("records:\n  optional-request: [item.id]\nc:\n  outputs:\n    reply: stock_nl_reply.h\n", "setting `item.id`: a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies" ; "a request path of a set")]
#[test_case("c:\n  validate-guard: HAVE-VALIDATE\n  outputs:\n    family: stock_nl_family.h\n", "the validate guard: `HAVE-VALIDATE` cannot be part of a C identifier" ; "a validate guard with a hyphen")]
#[test_case("c:\n  split-ops: true\n  policy-header: stock_nl_policy.h\n  outputs:\n    policy: stock_nl_policy.h\n    family: stock_nl_family.h\n", "the operation table: `split_ops` with the `policy_header` setting is not supported" ; "a policy header with split ops")]
#[test_case("c:\n  license: GPL-2.0\n  outputs:\n    uapi: stock.h\n", "the SPDX line of the spec is `MIT`, but `GPL-2.0` is required" ; "a license that the spec does not have")]
fn a_value_that_the_builder_refuses_gives_its_error_and_names_the_settings_file(
    text: &str,
    message: &str,
) {
    let x = settings(
        &format!(
            "settings-c-{}",
            message.replace(|x: char| !x.is_alphanumeric(), "-")
        ),
        &format!("spec: stock.yaml\n{text}"),
    );

    let error = from_settings(&x)
        .expect("a valid settings file")
        .write(x.parent().expect("a directory"))
        .expect_err("a refused value");

    assert_eq!(error.to_string(), format!("{}: {message}", x.display()));
}
