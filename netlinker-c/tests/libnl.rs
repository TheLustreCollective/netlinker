use netlinker_c::configure;
use std::{fs, path::PathBuf, process::Command};
use test_case::test_matrix;

const STUB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stub");

fn compile(compiler: &str, std: &str, dir: &str, files: &[(&str, String)]) -> (bool, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(dir);

    fs::create_dir_all(&dir).expect("a scratch directory");

    for (name, text) in files {
        fs::write(dir.join(name), text).expect("a scratch file");
    }

    let x = Command::new(compiler)
        .args([
            "-fsyntax-only",
            "-pedantic",
            "-Wall",
            "-Wextra",
            "-Werror",
            std,
        ])
        .arg(format!("-I{STUB}"))
        .arg(format!("-I{}", dir.display()))
        .arg(dir.join("main.c"))
        .output()
        .unwrap_or_else(|e| panic!("the C compiler `{compiler}` does not run on this host: {e}"));

    (
        x.status.success(),
        String::from_utf8_lossy(&x.stderr).into_owned(),
    )
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_runtime_header_is_valid_c(compiler: &str, std: &str) {
    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("main.c", "#include <netlinker.h>\n".to_owned()),
    ];

    assert_eq!(
        compile(compiler, std, &format!("runtime-{compiler}{std}"), &files),
        (true, String::new())
    );
}
