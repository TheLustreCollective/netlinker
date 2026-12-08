use netlinker_build::settings::{C, Records};
use netlinker_c::{Builder, Error, Output, Source, configure, from_settings};
use netlinker_fixtures::{keys, scratch, setters};
use std::{collections::BTreeSet, fs, path::PathBuf};

const STOCK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reply/stock.yaml");

const SETTINGS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/reply/stock.settings.yaml"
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
    ]
    .into_iter()
    .fold(configure(), Builder::optional)
    .one_of("route")
    .reply_header("stock_nl_reply.h")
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

#[test]
fn the_settings_file_of_the_stock_spec_gives_the_output_of_the_equal_builder_calls() {
    let root = scratch(env!("CARGO_TARGET_TMPDIR"), "settings-stock");

    from_settings(SETTINGS).unwrap().write(&root).unwrap();

    let source = Source::parse("stock.yaml", &fs::read_to_string(STOCK).unwrap()).unwrap();

    let expected = [
        ("stock.h", stock().generate(&source, Output::Uapi)),
        (
            "stock_nl_policy.h",
            stock().generate(&source, Output::Policy),
        ),
        (
            "stock_nl_family.h",
            stock().generate(&source, Output::Family),
        ),
        ("stock_nl_reply.h", stock().generate(&source, Output::Reply)),
        ("stock_nl_user.h", stock().generate(&source, Output::User)),
        ("netlinker.h", stock().runtime()),
    ]
    .map(|(name, x)| (name, x.unwrap()));

    let written = expected
        .clone()
        .map(|(name, _)| (name, fs::read_to_string(root.join(name)).unwrap()));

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
fn a_spec_that_does_not_exist_names_the_settings_file_and_the_spec() {
    let x = settings("settings-c-no-spec", "spec: none.yaml\n");

    assert!(matches!(
        from_settings(&x),
        Err(Error::Settings { file, source })
            if file == x.display().to_string()
                && matches!(&*source, Error::Io { path, .. } if *path == x.with_file_name("none.yaml").display().to_string())
    ));
}

#[test]
fn a_refused_path_gives_the_error_of_the_builder_and_names_the_settings_file() {
    let x = settings(
        "settings-c-refused",
        "spec: stock.yaml\nc:\n  reply-header: stock_nl_reply.h\n  push: [lists.nothing]\n  outputs:\n    reply: stock_nl_reply.h\n",
    );

    let error = from_settings(&x)
        .unwrap()
        .write(x.parent().unwrap())
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "{}: setting `lists.nothing`: no attribute `nothing`",
            x.display()
        )
    );
}
