use netlinker_c::{Output, Source, configure};
use std::{fs, io::Write as _, path::PathBuf, process::Command};

#[test]
fn the_uapi_header_is_valid_c() {
    let Ok(_) = Command::new("cc").arg("--version").output() else {
        writeln!(
            std::io::stderr(),
            "skipped: no C compiler `cc` on this host"
        )
        .unwrap();

        return;
    };

    let source = Source::parse("tests/sample.yaml", include_str!("sample.yaml")).unwrap();

    let header = configure()
        .kernel_doc(true)
        .generate(&source, Output::Uapi)
        .unwrap();

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sample.h");

    fs::write(&path, header).unwrap();

    let x = Command::new("cc")
        .args([
            "-fsyntax-only",
            "-std=c99",
            "-pedantic",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-x",
            "c",
        ])
        .arg(&path)
        .output()
        .unwrap();

    assert_eq!(
        (x.status.success(), String::from_utf8_lossy(&x.stderr)),
        (true, "".into())
    );
}
