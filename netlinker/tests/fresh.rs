use netlinker_build::{Builder, Unknown, configure, spec::Spec};
use std::{env, fs, path::Path};
use test_case::test_case;

#[test_case(configure(), "gadget.rs" ; "strict")]
#[test_case(configure().operations(["stat"]).unknown_attributes(Unknown::Ignore), "gadget_lenient.rs" ; "lenient")]
fn the_committed_output_matches_the_generator(builder: Builder, file: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let spec: Spec = fs::read_to_string(dir.join("gadget.yaml"))
        .expect("the fixture spec")
        .parse()
        .expect("a valid fixture spec");
    let fresh = builder.generate(&spec).expect("output for the fixture");
    let path = dir.join(file);

    if env::var_os("NETLINKER_REFRESH").is_some() {
        fs::write(&path, &fresh).expect("a writable fixture");
    }

    assert!(
        fs::read_to_string(&path).is_ok_and(|x| x == fresh),
        "{} is stale: run `NETLINKER_REFRESH=1 cargo test -p netlinker --test fresh`",
        path.display()
    );
}
