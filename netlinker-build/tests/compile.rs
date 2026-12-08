use netlinker_build::{Error, configure, spec::Strict};
use netlinker_fixtures::scratch;
use std::fs;

const SPEC: &str = "
name: sample
doc: A sample family.
attribute-sets:
  - name: top
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: top
      do:
        reply:
          attributes: [id]
";

#[test]
fn compile_writes_the_family_file_into_the_out_dir() {
    let x = scratch(env!("CARGO_TARGET_TMPDIR"), "compile");
    let spec = x.join("sample.yaml");

    fs::write(&spec, SPEC).unwrap();

    let file = configure().out_dir(&x).compile::<Strict>(&spec).unwrap();

    let out = x.join("sample.rs");

    assert_eq!(
        (
            &file,
            fs::read_to_string(&out)
                .unwrap()
                .contains("pub struct Get {")
        ),
        (&out, true)
    );
}

#[test]
fn compile_names_a_spec_that_it_cannot_read() {
    let spec = scratch(env!("CARGO_TARGET_TMPDIR"), "missing").join("none.yaml");
    let x = configure()
        .out_dir(scratch(env!("CARGO_TARGET_TMPDIR"), "missing"))
        .compile::<Strict>(&spec);

    assert!(matches!(x, Err(Error::Io { path, .. }) if path == spec.display().to_string()));
}

#[test]
fn compile_needs_an_out_dir() {
    let x = scratch(env!("CARGO_TARGET_TMPDIR"), "bare");
    let spec = x.join("sample.yaml");

    fs::write(&spec, SPEC).unwrap();

    assert!(matches!(
        configure().compile::<Strict>(&spec),
        Err(Error::OutDir)
    ));
}
