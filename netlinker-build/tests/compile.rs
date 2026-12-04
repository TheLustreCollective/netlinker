use netlinker_build::{Error, configure, spec::Strict};
use std::{fs, path::PathBuf};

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

fn dir(name: &str) -> PathBuf {
    let x = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);

    fs::create_dir_all(&x).expect("a scratch directory");

    x
}

#[test]
fn compile_writes_the_family_file_into_the_out_dir() {
    let x = dir("compile");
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
    let spec = dir("missing").join("none.yaml");
    let x = configure().out_dir(dir("missing")).compile::<Strict>(&spec);

    assert!(matches!(x, Err(Error::Io { path, .. }) if path == spec.display().to_string()));
}

#[test]
fn compile_needs_an_out_dir() {
    let x = dir("bare");
    let spec = x.join("sample.yaml");

    fs::write(&spec, SPEC).unwrap();

    assert!(matches!(
        configure().compile::<Strict>(&spec),
        Err(Error::OutDir)
    ));
}
