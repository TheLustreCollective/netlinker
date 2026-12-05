use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.yaml");

fn dir(name: &str) -> PathBuf {
    let x = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);

    fs::create_dir_all(&x).expect("a scratch directory");

    x
}

fn run(dir: &Path, check: bool) -> Output {
    let mut x = Command::new(env!("CARGO_BIN_EXE_netlinker-c"));

    x.arg(SAMPLE)
        .arg("--uapi")
        .arg(dir.join("sample.h"))
        .arg("--policy")
        .arg(dir.join("sample_policy.h"))
        .args(["--licence", "MIT"]);

    if check {
        x.arg("--check");
    }

    x.output().expect("the tool runs")
}

#[test]
fn check_passes_on_the_files_that_the_tool_wrote() {
    let x = dir("cli-same");

    let codes = [run(&x, false), run(&x, true)].map(|x| x.status.code());

    assert_eq!(codes, [Some(0), Some(0)]);
}

#[test]
fn check_names_each_file_that_differs() {
    let x = dir("cli-differs");

    run(&x, false);

    fs::write(x.join("sample.h"), "/* edited */\n").unwrap();

    let out = run(&x, true);

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned()
        ),
        (
            Some(1),
            format!(
                "{}: line 1: the committed file has \"/* edited */\", the generator gives \"/* SPDX-License-Identifier: MIT */\"\n",
                x.join("sample.h").display()
            )
        )
    );
}

#[test]
fn an_error_exits_2_with_its_message() {
    let x = dir("cli-error");

    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(SAMPLE)
        .arg("--uapi")
        .arg(x.join("sample.h"))
        .args(["--licence", "GPL-2.0"])
        .output()
        .unwrap();

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned()
        ),
        (
            Some(2),
            "error: the SPDX line of the spec is `MIT`, but `GPL-2.0` is required\n".to_owned()
        )
    );
}
