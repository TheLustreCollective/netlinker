use netlinker_build::{
    Builder, Unknown, Visibility, configure, from_settings,
    spec::{Spec, Strict},
};
use netlinker_fixtures::scratch;
use std::{env, fs, path::Path};
use test_case::test_case;

fn tuned() -> Builder {
    configure()
        .build_server(true)
        .operations(["stat", "get"])
        .rename(".", "Widget")
        .rename("stat", "Status")
        .rename("link", "Peer")
        .rename("device.counter", "count")
        .field_type("device.port", "super::Port")
        .extern_path("mode", "super::strict::Mode")
        .optional_request("get.name")
        .type_attribute("stat", "#[derive(Eq)]")
        .field_attribute("device.id", "#[doc(alias = \"ident\")]")
}

fn every() -> Builder {
    configure()
        .optional("link.peer")
        .optional("link.speed")
        .optional_request("get.name")
        .optional_reply("stat.mode")
        .one_of("link")
        .operations(["get", "stat", "peer"])
        .build_client(false)
        .build_server(true)
        .unknown_attributes(Unknown::Ignore)
        .visibility(Visibility::Crate)
        .rename(".", "Widget")
        .rename("stat", "Status")
        .rename("device.counter", "count")
        .field_type("device.port", "super::Port")
        .type_attribute("stat", "#[derive(Eq)]")
        .field_attribute("device.id", "#[doc(alias = \"ident\")]")
        .extern_path("mode", "super::strict::Mode")
}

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
    .fold(configure().build_server(true), Builder::optional)
    .one_of("route")
}

fn intake() -> Builder {
    [
        "item.small",
        "item.half",
        "item.id",
        "item.size",
        "item.delta",
        "item.shift",
        "item.offset",
        "item.balance",
        "item.count",
        "item.change",
        "item.port",
        "item.addr",
        "item.state",
        "item.name",
        "item.blob",
        "item.owner",
        "owner.uid",
        "owner.home",
        "home.path",
        "shelf.row",
    ]
    .into_iter()
    .fold(configure(), Builder::optional)
}

#[test_case(configure().build_server(true), "gadget/gadget.yaml", "gadget/strict.rs" ; "strict")]
#[test_case(configure().build_server(true).operations(["stat"]).unknown_attributes(Unknown::Ignore), "gadget/gadget.yaml", "gadget/lenient.rs" ; "lenient")]
#[test_case(tuned(), "gadget/gadget.yaml", "gadget/tuned.rs" ; "tuned")]
#[test_case(configure().operations(["stat"]).field_type("device.counter", "super::Count"), "gadget/gadget.yaml", "gadget/decoded.rs" ; "decoded")]
#[test_case(configure(), "beacon/beacon.yaml", "beacon/beacon.rs" ; "beacon")]
#[test_case(configure().visibility(Visibility::Crate), "beacon/beacon.yaml", "beacon/hidden.rs" ; "hidden")]
#[test_case(configure().unknown_attributes(Unknown::Ignore), "nlctrl/nlctrl.yaml", "nlctrl/nlctrl.rs" ; "nlctrl")]
#[test_case(configure().optional("via.wire").optional("via.radio").one_of("via"), "relay/relay.yaml", "relay/relay.rs" ; "relay")]
#[test_case(stock(), "../netlinker-c/tests/reply/stock.yaml", "stock/stock.rs" ; "stock")]
#[test_case(intake(), "../netlinker-c/tests/intake/intake.yaml", "intake/intake.rs" ; "intake")]
#[test_case(configure(), "../netlinker-c/tests/request.yaml", "batch/batch.rs" ; "batch")]
fn the_committed_output_matches_the_generator(builder: Builder, spec: &str, file: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));

    let spec: Spec = fs::read_to_string(dir.join(spec))
        .expect("the fixture spec")
        .parse()
        .expect("a valid fixture spec");

    fresh(
        &dir.join(file),
        &builder.generate(&spec).expect("output for the fixture"),
    );
}

#[test_case("tally" ; "tally")]
#[test_case("hush" ; "hush")]
fn the_committed_module_family_matches_its_settings_file(name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));

    let file = from_settings(dir.join(format!("../netlinker-c/tests/module/{name}.settings.yaml")))
        .expect("a valid settings file")
        .out_dir(scratch(
            env!("CARGO_TARGET_TMPDIR"),
            &format!("{name}-settings"),
        ))
        .compile::<Strict>()
        .expect("a written family file");

    fresh(
        &dir.join(format!("{name}/{name}.rs")),
        &fs::read_to_string(file).expect("the family file"),
    );
}

fn fresh(path: &Path, text: &str) {
    if env::var_os("NETLINKER_REFRESH").is_some() {
        fs::write(path, text).expect("a writable fixture");
    }

    assert!(
        fs::read_to_string(path).is_ok_and(|x| x == text),
        "{} is stale: run `NETLINKER_REFRESH=1 cargo test -p netlinker-fixtures --test fresh`",
        path.display()
    );
}

#[test_case(stock(), "../netlinker-c/tests/reply", "stock" ; "stock")]
#[test_case(every(), "gadget", "gadget" ; "every key")]
fn a_settings_file_gives_the_output_of_the_equal_builder_calls(
    builder: Builder,
    dir: &str,
    name: &str,
) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);

    let spec: Spec = fs::read_to_string(dir.join(format!("{name}.yaml")))
        .expect("the spec")
        .parse()
        .expect("a valid spec");

    let file = from_settings(dir.join(format!("{name}.settings.yaml")))
        .expect("a valid settings file")
        .out_dir(scratch(
            env!("CARGO_TARGET_TMPDIR"),
            &format!("{name}-settings"),
        ))
        .compile::<Strict>()
        .expect("a written family file");

    assert_eq!(
        fs::read_to_string(file).expect("the family file"),
        builder.generate(&spec).expect("output for the spec")
    );
}
