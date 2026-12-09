use insta::assert_debug_snapshot;
use netlinker_build::{Error, from_settings, settings::File, spec::Strict};
use netlinker_fixtures::scratch;
use std::{fs, path::PathBuf};
use test_case::test_case;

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

fn settings(name: &str, text: &str) -> PathBuf {
    let x = scratch(
        env!("CARGO_TARGET_TMPDIR"),
        &format!(
            "settings-{}",
            name.replace(|x: char| !x.is_alphanumeric(), "-")
        ),
    );

    fs::write(x.join("sample.yaml"), SPEC).expect("a written spec");

    fs::write(x.join("sample.settings.yaml"), text).expect("a written settings file");

    x.join("sample.settings.yaml")
}

#[test]
fn a_settings_file_with_every_key() {
    assert_debug_snapshot!(File::read("tests/settings/every.settings.yaml").unwrap());
}

#[test_case("spec: sample.yaml\nspek: sample.yaml\n", "unknown field `spek`" ; "an unknown key at the top")]
#[test_case("spec: sample.yaml\nrecords:\n  optionl: [top.id]\n", "unknown field `optionl`" ; "an unknown key in records")]
#[test_case("spec: sample.yaml\nrust:\n  client: false\n", "unknown field `client`" ; "an unknown key in rust")]
#[test_case("spec: sample.yaml\nc:\n  kernel-docs: true\n", "unknown field `kernel-docs`" ; "an unknown key in c")]
#[test_case("spec: sample.yaml\nc:\n  outputs:\n    uapy: sample.h\n", "unknown field `uapy`" ; "an unknown key in the outputs")]
#[test_case("records:\n  optional: [top.id]\n", "missing field `spec`" ; "no spec")]
#[test_case("spec: sample.yaml\nrust:\n  build-server: maybe\n", "invalid boolean" ; "a wrong value type")]
fn a_settings_file_that_does_not_parse_names_the_file_and_the_problem(text: &str, problem: &str) {
    let path = settings(problem, text);

    assert!(matches!(
        File::read(&path),
        Err(Error::Settings { file, source })
            if file == path.display().to_string()
                && matches!(&*source, Error::Parse { message } if message.contains(problem))
    ));
}

#[test]
fn a_spec_that_does_not_exist_names_the_settings_file_and_the_spec() {
    let x = settings("no spec", "spec: none.yaml\n");

    let error = from_settings(&x)
        .unwrap()
        .out_dir(x.parent().unwrap())
        .compile::<Strict>()
        .unwrap_err();

    assert!(matches!(
        error,
        Error::Settings { file, source }
            if file == x.display().to_string()
                && matches!(&*source, Error::Io { path, .. } if *path == x.with_file_name("none.yaml").display().to_string())
    ));
}

#[test_case("records:\n  optional: [top.name]\n", "setting `top.name`: the path matches nothing in the output" ; "a path that names no attribute")]
#[test_case("records:\n  one-of: [top.id]\n", "setting `top.id`: this setting needs the path of an attribute set" ; "a path that the setting refuses")]
fn a_refused_path_gives_the_error_of_the_builder_and_names_the_settings_file(
    records: &str,
    message: &str,
) {
    let x = settings(message, &format!("spec: sample.yaml\n{records}"));

    let error = from_settings(&x)
        .expect("a valid settings file")
        .out_dir(x.parent().expect("a directory"))
        .compile::<Strict>()
        .expect_err("a refused path");

    assert_eq!(error.to_string(), format!("{}: {message}", x.display()));
}

#[test]
fn a_settings_file_that_does_not_exist_is_an_error_that_names_it() {
    let x = settings("absent", "spec: sample.yaml\n").with_file_name("none.settings.yaml");

    assert!(matches!(
        from_settings(&x),
        Err(Error::Io { path, .. }) if path == x.display().to_string()
    ));
}
