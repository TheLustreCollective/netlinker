use netlinker_fixtures::scratch;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use test_case::test_case;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.yaml");

fn run(dir: &Path, check: bool) -> Output {
    let mut x = Command::new(env!("CARGO_BIN_EXE_netlinker-c"));

    x.arg(SAMPLE)
        .arg("--uapi")
        .arg(dir.join("sample.h"))
        .arg("--policy")
        .arg(dir.join("sample_policy.h"));

    if check {
        x.arg("--check");
    }

    x.output().expect("the tool runs")
}

#[test]
fn check_passes_on_the_files_that_the_tool_wrote() {
    let x = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-same");

    let codes = [run(&x, false), run(&x, true)].map(|x| x.status.code());

    assert_eq!(codes, [Some(0), Some(0)]);
}

#[test]
fn check_names_each_file_that_differs() {
    let x = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-differs");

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
    let x = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-error");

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

const KERNEL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kernel.yaml");

const SETTINGS: [&str; 6] = [
    "--validate-guard",
    "HAVE_GENL_VALIDATE",
    "--resv-start-op-guard",
    "HAVE_GENL_RESV_START_OP",
    "--parallel-ops",
    "--netnsok",
];

fn family(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(KERNEL)
        .arg("--family")
        .arg(path)
        .args(args)
        .output()
        .expect("the tool runs")
}

#[test]
fn the_family_header_follows_the_settings() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-family").join("relay_nl_family.h");

    family(&path, &SETTINGS);

    let expected = netlinker_c::configure()
        .validate_guard("HAVE_GENL_VALIDATE")
        .resv_start_op_guard("HAVE_GENL_RESV_START_OP")
        .parallel_ops(true)
        .netnsok(true)
        .generate(
            &netlinker_c::Source::read(KERNEL).unwrap(),
            netlinker_c::Output::Family,
        )
        .unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), expected);
}

#[test]
fn check_of_the_family_header_uses_the_settings() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-family-check").join("relay_nl_family.h");

    let check: Vec<_> = SETTINGS.iter().copied().chain(["--check"]).collect();

    let codes = [
        family(&path, &SETTINGS),
        family(&path, &check),
        family(&path, &["--check"]),
    ]
    .map(|x| x.status.code());

    assert_eq!(codes, [Some(0), Some(0), Some(1)]);
}

#[test_case(&["--validate-guard", "HAVE_GENL_VALIDATE"] ; "the validate guard")]
#[test_case(&["--resv-start-op-guard", "HAVE_GENL_RESV_START_OP"] ; "the resv_start_op guard")]
#[test_case(&["--parallel-ops"] ; "parallel ops")]
#[test_case(&["--netnsok"] ; "netnsok")]
fn a_setting_of_the_family_header_requires_the_family_header(setting: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(KERNEL)
        .arg("--uapi")
        .arg(scratch(env!("CARGO_TARGET_TMPDIR"), "cli-requires").join("relay.h"))
        .args(setting)
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        (
            Some(2),
            "error: the following required arguments were not provided:\n  --family <FAMILY>"
                .to_owned()
        )
    );
}

#[test]
fn kernel_doc_requires_the_uapi_header() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(KERNEL)
        .arg("--family")
        .arg(scratch(env!("CARGO_TARGET_TMPDIR"), "cli-kernel-doc").join("family.h"))
        .arg("--kernel-doc")
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        (
            Some(2),
            "error: the following required arguments were not provided:\n  --uapi <UAPI>"
                .to_owned()
        )
    );
}

#[test]
fn the_runtime_header_needs_no_spec() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-runtime").join("netlinker.h");

    let codes = [false, true].map(|check| {
        let mut x = Command::new(env!("CARGO_BIN_EXE_netlinker-c"));

        x.arg("--runtime").arg(&path);

        if check {
            x.arg("--check");
        }

        x.output().expect("the tool runs").status.code()
    });

    assert_eq!(codes, [Some(0), Some(0)]);
}

#[test]
fn a_spec_output_needs_the_spec() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg("--uapi")
        .arg(scratch(env!("CARGO_TARGET_TMPDIR"), "cli-no-spec").join("x.h"))
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        (
            Some(2),
            "error: the following required arguments were not provided:\n  <SPEC>".to_owned()
        )
    );
}

const READER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reader.yaml");

#[test]
fn the_user_header_includes_the_runtime_header_of_the_setting() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-user").join("reader.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(READER)
        .arg("--user")
        .arg(&path)
        .args(["--runtime-header", "netlinker/runtime.h"])
        .output()
        .expect("the tool runs");

    assert_eq!(
        fs::read_to_string(&path)
            .map(|x| x.lines().any(|l| l == "#include <netlinker/runtime.h>"))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

const SIZED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sized.yaml");

#[test]
fn the_user_header_reads_each_operation_of_the_sized_read_flags_at_its_size() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-sized-read").join("sized.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(SIZED)
        .arg("--user")
        .arg(&path)
        .args(["--sized-read", "list", "--sized-read", "scan"])
        .output()
        .expect("the tool runs");

    let expected = netlinker_c::configure()
        .sized_reads(["list", "scan"])
        .generate(
            &netlinker_c::Source::read(SIZED).expect("a valid spec"),
            netlinker_c::Output::User,
        )
        .map_err(|e| e.to_string());

    assert_eq!(
        fs::read_to_string(path).map_err(|e| e.to_string()),
        expected
    );
}

#[test]
fn the_runtime_header_setting_requires_the_user_header() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(READER)
        .arg("--uapi")
        .arg(scratch(env!("CARGO_TARGET_TMPDIR"), "cli-runtime-header").join("reader.h"))
        .args(["--runtime-header", "x.h"])
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        (
            Some(2),
            "error: the following required arguments were not provided:\n  --user <USER>"
                .to_owned()
        )
    );
}

#[test]
fn the_family_header_includes_the_uapi_header_behind_the_kernel_include_prefix() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-kernel-include-prefix").join("family.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(KERNEL)
        .arg("--family")
        .arg(&path)
        .args(["--kernel-include-prefix", "uapi/"])
        .output()
        .expect("the tool runs");

    assert_eq!(
        fs::read_to_string(&path)
            .map(|x| x.lines().any(|l| l == "#include <uapi/linux/relay.h>"))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test]
fn the_kernel_include_prefix_requires_a_kernel_header() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(KERNEL)
        .arg("--user")
        .arg(
            scratch(
                env!("CARGO_TARGET_TMPDIR"),
                "cli-kernel-include-prefix-user",
            )
            .join("relay.h"),
        )
        .args(["--kernel-include-prefix", "uapi/"])
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        (
            Some(2),
            "error: the following required arguments were not provided:\n  <--policy <POLICY>|--family <FAMILY>|--reply <REPLY>>"
                .to_owned()
        )
    );
}

const LISTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reply/lists.yaml");

#[test]
fn the_reply_header_writes_each_list_of_the_push_flags_as_a_pushed_list() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-push").join("lists_nl_reply.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(LISTS)
        .arg("--reply")
        .arg(&path)
        .args(["--push", "walk.tag", "--push", "shelf.slot"])
        .output()
        .expect("the tool runs");

    let expected = netlinker_c::configure()
        .push("walk.tag")
        .push("shelf.slot")
        .generate(
            &netlinker_c::Source::read(LISTS).unwrap(),
            netlinker_c::Output::Reply,
        )
        .unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), expected);
}

#[test]
fn the_push_flag_requires_the_reply_header() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(LISTS)
        .arg("--uapi")
        .arg(scratch(env!("CARGO_TARGET_TMPDIR"), "cli-push-requires").join("lists.h"))
        .args(["--push", "walk.tag"])
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        (
            Some(2),
            "error: the following required arguments were not provided:\n  --reply <REPLY>"
                .to_owned()
        )
    );
}
