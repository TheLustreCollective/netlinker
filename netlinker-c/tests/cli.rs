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
        .args(["--license", "GPL-2.0"])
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
#[test_case(&["--split-ops"] ; "split ops")]
#[test_case(&["--split-ops-guard", "HAVE_GENL_SPLIT_OPS"] ; "the split ops guard")]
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
fn the_reply_header_writes_the_partial_put_of_each_list_of_the_partial_flags() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-partial").join("lists_nl_reply.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(LISTS)
        .arg("--reply")
        .arg(&path)
        .args(["--partial", "walk.shelf"])
        .output()
        .expect("the tool runs");

    let expected = netlinker_c::configure()
        .partial("walk.shelf")
        .generate(
            &netlinker_c::Source::read(LISTS).unwrap(),
            netlinker_c::Output::Reply,
        )
        .unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), expected);
}

#[test]
fn the_policy_header_flag_writes_the_family_header_that_includes_the_policy_header() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-policy-header").join("relay_nl_family.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(KERNEL)
        .arg("--family")
        .arg(&path)
        .args(["--policy-header", "relay_nl_policy.h"])
        .output()
        .expect("the tool runs");

    let expected = netlinker_c::configure()
        .policy_header("relay_nl_policy.h")
        .generate(
            &netlinker_c::Source::read(KERNEL).unwrap(),
            netlinker_c::Output::Family,
        )
        .unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), expected);
}

const VALUES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reply/values.yaml");

#[test]
fn the_reply_header_writes_each_list_of_the_push_values_flags_as_a_list_put_by_value() {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), "cli-push-values").join("values_nl_reply.h");

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(VALUES)
        .arg("--reply")
        .arg(&path)
        .args([
            "--push-values",
            "walk.counter",
            "--push-values",
            "shelf.counter",
        ])
        .output()
        .expect("the tool runs");

    let expected = netlinker_c::configure()
        .push_values("walk.counter")
        .push_values("shelf.counter")
        .generate(
            &netlinker_c::Source::read(VALUES).unwrap(),
            netlinker_c::Output::Reply,
        )
        .unwrap();

    assert_eq!(fs::read_to_string(path).unwrap(), expected);
}

#[test]
fn the_push_values_flag_requires_the_reply_header() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg(VALUES)
        .arg("--uapi")
        .arg(scratch(env!("CARGO_TARGET_TMPDIR"), "cli-push-values-requires").join("values.h"))
        .args(["--push-values", "walk.counter"])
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

#[test_case("cli-split", &["--split-ops"], netlinker_c::configure().split_ops(true) ; "split ops")]
#[test_case("cli-split-guard", &["--split-ops-guard", "HAVE_GENL_SPLIT_OPS"], netlinker_c::configure().split_ops_guard("HAVE_GENL_SPLIT_OPS") ; "the split ops guard")]
fn the_family_header_follows_the_split_setting(
    name: &str,
    args: &[&str],
    builder: netlinker_c::Builder,
) {
    let path = scratch(env!("CARGO_TARGET_TMPDIR"), name).join("relay_nl_family.h");

    family(&path, args);

    let expected = builder
        .generate(
            &netlinker_c::Source::read(KERNEL).expect("a valid spec"),
            netlinker_c::Output::Family,
        )
        .expect("a header");

    assert_eq!(
        fs::read_to_string(path).expect("the written header"),
        expected
    );
}

#[test]
fn split_ops_and_its_guard_are_one_choice() {
    let out = family(
        &scratch(env!("CARGO_TARGET_TMPDIR"), "cli-split-both").join("relay_nl_family.h"),
        &["--split-ops", "--split-ops-guard", "HAVE_GENL_SPLIT_OPS"],
    );

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .map(str::to_owned)
        ),
        (
            Some(2),
            Some(
                "error: the argument '--split-ops' cannot be used with '--split-ops-guard <MACRO>'"
                    .to_owned()
            )
        )
    );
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

const STOCK_OUTPUTS: [&str; 6] = [
    "stock.h",
    "stock_nl_policy.h",
    "stock_nl_family.h",
    "stock_nl_reply.h",
    "stock_nl_user.h",
    "netlinker.h",
];

fn fresh(name: &str) -> std::path::PathBuf {
    scratch(
        env!("CARGO_TARGET_TMPDIR"),
        &format!("{name}-{}", std::process::id()),
    )
}

fn settings(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["--settings", "tests/reply/stock.settings.yaml", "--root"])
        .arg(root)
        .args(args)
        .output()
        .expect("the tool runs")
}

#[test]
fn the_settings_flag_writes_each_output_of_the_file_below_the_root() {
    let root = fresh("cli-settings-writes");

    let code = settings(&root, &[]).status.code();

    let mut written: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .map(|x| x.unwrap().file_name().to_string_lossy().into_owned())
        .collect();

    written.sort();

    let mut expected = STOCK_OUTPUTS.map(str::to_owned).to_vec();

    expected.sort();

    assert_eq!((code, written), (Some(0), expected));
}

#[test]
fn the_settings_flag_gives_the_bytes_of_the_equal_flags() {
    let root = fresh("cli-settings-bytes");
    let flags = fresh("cli-flags-bytes");

    settings(&root, &[]);

    Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reply"))
        .arg("stock.yaml")
        .args(
            [
                "--uapi",
                "--policy",
                "--family",
                "--reply",
                "--user",
                "--runtime",
            ]
            .iter()
            .zip(STOCK_OUTPUTS)
            .flat_map(|(flag, name)| [(*flag).into(), flags.join(name).into_os_string()]),
        )
        .args([
            "--optional",
            "optionals.weight",
            "--optional",
            "optionals.note",
            "--optional",
            "optionals.extra",
            "--optional",
            "optionals.parent",
            "--optional",
            "owner.alias",
            "--optional",
            "route.wire",
            "--optional",
            "route.hops",
            "--optional",
            "counter.limit",
            "--one-of",
            "route",
            "--reply-header",
            "stock_nl_reply.h",
        ])
        .output()
        .expect("the tool runs");

    let read = |dir: &Path| STOCK_OUTPUTS.map(|x| fs::read(dir.join(x)).unwrap());

    assert_eq!(read(&root), read(&flags));
}

#[test_case(&["tests/reply/stock.yaml"] ; "the spec")]
#[test_case(&["--uapi", "stock.h"] ; "an output flag")]
#[test_case(&["--optional", "owner.alias"] ; "a setting flag")]
#[test_case(&["--parallel-ops"] ; "a switch")]
fn the_settings_flag_refuses_a_flag_of_the_file(args: &[&str]) {
    let out = settings(
        &scratch(env!("CARGO_TARGET_TMPDIR"), "cli-settings-conflict"),
        args,
    );

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .starts_with("error: the argument '--settings <FILE>' cannot be used with")
        ),
        (Some(2), true)
    );
}

#[test]
fn check_of_the_settings_file_passes_on_the_files_that_the_tool_wrote() {
    let root = fresh("cli-settings-same");

    let codes = [settings(&root, &[]), settings(&root, &["--check"])].map(|x| x.status.code());

    assert_eq!(codes, [Some(0), Some(0)]);
}

#[test]
fn check_of_the_settings_file_names_a_stale_file_and_writes_nothing() {
    let root = fresh("cli-settings-stale");

    settings(&root, &[]);

    fs::write(root.join("stock_nl_reply.h"), "/* edited */\n").unwrap();

    let out = settings(&root, &["--check"]);

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            fs::read_to_string(root.join("stock_nl_reply.h")).unwrap()
        ),
        (
            Some(1),
            format!(
                "{}: line 1: the committed file has \"/* edited */\", the generator gives \"/* SPDX-License-Identifier: MIT */\"\n",
                root.join("stock_nl_reply.h").display()
            ),
            "/* edited */\n".to_owned()
        )
    );
}

#[test]
fn check_of_the_settings_file_with_an_output_that_does_not_exist_exits_2_and_names_both_files() {
    let root = fresh("cli-settings-absent");

    let out = settings(&root, &["--check"]);

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).starts_with(&format!(
                "error: tests/reply/stock.settings.yaml: {}: ",
                root.join("stock.h").display()
            ))
        ),
        (Some(2), true)
    );
}

#[test]
fn a_settings_file_that_does_not_exist_exits_2_and_names_it() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["--settings", "tests/reply/none.settings.yaml"])
        .output()
        .expect("the tool runs");

    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
                .starts_with("error: tests/reply/none.settings.yaml: ")
        ),
        (Some(2), true)
    );
}

#[test]
fn check_of_the_settings_file_passes_from_each_working_directory() {
    let root = fresh("cli-settings-directories");

    settings(&root, &[]);

    let check = |dir: &str, file: &str| {
        Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
            .current_dir(dir)
            .args(["--settings", file, "--check", "--root"])
            .arg(&root)
            .output()
            .expect("the tool runs")
            .status
            .code()
    };

    assert_eq!(
        (
            check(
                env!("CARGO_MANIFEST_DIR"),
                "tests/reply/stock.settings.yaml"
            ),
            check(
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reply"),
                "stock.settings.yaml"
            )
        ),
        (Some(0), Some(0))
    );
}

#[test]
fn the_version_flag_prints_the_version_of_the_crate() {
    let out = Command::new(env!("CARGO_BIN_EXE_netlinker-c"))
        .arg("--version")
        .output()
        .expect("the tool runs");

    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        concat!("netlinker-c ", env!("CARGO_PKG_VERSION"), "\n")
    );
}
