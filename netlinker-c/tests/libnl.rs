use netlinker_c::{Output, Source, configure};
use std::{fs, path::PathBuf, process::Command};
use test_case::test_matrix;

const STUB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stub");

const CASES: &str = "struct wire {
\tconst char *name;
\tconst unsigned char *data;
\tsize_t len;
};

static const unsigned char one[] = { 0 };

static const struct wire cases[] = { { \"a\", one, 1 } };
static const struct wire get_cases[] = { { \"a\", one, 1 } };
static const struct wire scan_cases[] = { { \"a\", one, 1 } };
";

fn compile(compiler: &str, std: &str, dir: &str, files: &[(&str, String)]) -> (bool, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(dir);

    fs::create_dir_all(&dir).expect("a scratch directory");

    for (name, text) in files {
        let path = dir.join(name);

        fs::create_dir_all(path.parent().expect("a file in the scratch directory"))
            .expect("a scratch directory");

        fs::write(path, text).expect("a scratch file");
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

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_runtime_header_with_its_settings_changed_is_valid_c(compiler: &str, std: &str) {
    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        (
            "main.c",
            "#define NETLINKER_BUFFER 65536\n#define NETLINKER_CAP_ACK 0\n#include <netlinker.h>\n"
                .to_owned(),
        ),
    ];

    assert_eq!(
        compile(compiler, std, &format!("settings-{compiler}{std}"), &files),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_user_header_of_the_reader_is_valid_c(compiler: &str, std: &str) {
    let source =
        Source::parse("specs/reader.yaml", include_str!("reader.yaml")).expect("a valid spec");
    let header = |x| configure().generate(&source, x).expect("a header");

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("linux/reader.h", header(Output::Uapi)),
        ("reader.h", header(Output::User)),
        ("main.c", "#include <reader.h>\n".to_owned()),
    ];

    assert_eq!(
        compile(compiler, std, &format!("user-{compiler}{std}"), &files),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_user_header_of_a_family_with_an_event_is_valid_c(compiler: &str, std: &str) {
    let source =
        Source::parse("specs/watch.yaml", include_str!("event.yaml")).expect("a valid spec");
    let header = |x| configure().generate(&source, x).expect("a header");

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("linux/watch.h", header(Output::Uapi)),
        ("watch.h", header(Output::User)),
        ("main.c", "#include <watch.h>\n".to_owned()),
    ];

    assert_eq!(
        compile(compiler, std, &format!("event-{compiler}{std}"), &files),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_byte_case_driver_is_valid_c(compiler: &str, std: &str) {
    let header = |name, spec| {
        let source = Source::parse(format!("specs/{name}.yaml"), spec).expect("a valid spec");

        move |x| configure().generate(&source, x).expect("a header")
    };

    let reader = header("reader", include_str!("reader.yaml"));
    let watch = header("watch", include_str!("event.yaml"));

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("linux/reader.h", reader(Output::Uapi)),
        ("reader.h", reader(Output::User)),
        ("linux/watch.h", watch(Output::Uapi)),
        ("watch.h", watch(Output::User)),
        ("cases.h", CASES.to_owned()),
        ("main.c", include_str!("drivers/wire.c").to_owned()),
    ];

    assert_eq!(
        compile(compiler, std, &format!("wire-{compiler}{std}"), &files),
        (true, String::new())
    );
}
