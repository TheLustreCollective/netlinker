use netlinker_c::{Builder, Output, Source, configure, from_settings};
use netlinker_fixtures::scratch;
use std::{fs, process::Command};
use test_case::test_matrix;

const STUB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stub");

const TALLY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/module/tally.settings.yaml"
);
const HUSH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/module/hush.settings.yaml"
);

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
    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), dir);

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

const PLAIN: (&str, &str) = ("runtime", "#include <netlinker.h>\n");

const SETTINGS: (&str, &str) = (
    "settings",
    "#define NETLINKER_BUFFER 65536\n#define NETLINKER_CAP_ACK 0\n#include <netlinker.h>\n",
);

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"], [PLAIN, SETTINGS])]
fn the_runtime_header_is_valid_c(compiler: &str, std: &str, (label, main): (&str, &str)) {
    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("main.c", main.to_owned()),
    ];

    assert_eq!(
        compile(compiler, std, &format!("{label}-{compiler}{std}"), &files),
        (true, String::new())
    );
}

fn compile_user_header(
    compiler: &str,
    std: &str,
    label: &str,
    (name, spec): (&str, &str),
    builder: &Builder,
) -> (bool, String) {
    let source = Source::parse(format!("specs/{name}.yaml"), spec).expect("a valid spec");
    let header = |x| builder.generate(&source, x).expect("a header");

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        (&format!("linux/{name}.h"), header(Output::Uapi)),
        (&format!("{name}.h"), header(Output::User)),
        ("main.c", format!("#include <{name}.h>\n")),
    ];

    compile(compiler, std, &format!("{label}-{compiler}{std}"), &files)
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_user_header_of_the_reader_is_valid_c(compiler: &str, std: &str) {
    assert_eq!(
        compile_user_header(
            compiler,
            std,
            "user",
            ("reader", include_str!("reader.yaml")),
            &configure()
        ),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_user_header_of_a_family_with_an_event_is_valid_c(compiler: &str, std: &str) {
    assert_eq!(
        compile_user_header(
            compiler,
            std,
            "event",
            ("watch", include_str!("event.yaml")),
            &configure()
        ),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=c99", "-std=gnu11", "-std=c23"])]
fn the_user_header_with_sized_reads_is_valid_c(compiler: &str, std: &str) {
    assert_eq!(
        compile_user_header(
            compiler,
            std,
            "sized",
            ("sized", include_str!("sized.yaml")),
            &configure().sized_reads(["list"])
        ),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=gnu11", "-std=gnu17"])]
fn the_sized_reads_driver_is_valid_c(compiler: &str, std: &str) {
    let source =
        Source::parse("specs/sized.yaml", include_str!("sized.yaml")).expect("a valid spec");
    let header = |x| {
        configure()
            .sized_reads(["list"])
            .generate(&source, x)
            .expect("a header")
    };

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("linux/sized.h", header(Output::Uapi)),
        ("sized.h", header(Output::User)),
        ("main.c", include_str!("drivers/sized.c").to_owned()),
    ];

    assert_eq!(
        compile(
            compiler,
            std,
            &format!("sized-driver-{compiler}{std}"),
            &files
        ),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=gnu11", "-std=gnu17"])]
fn the_request_driver_is_valid_c(compiler: &str, std: &str) {
    let source =
        Source::parse("specs/batch.yaml", include_str!("request.yaml")).expect("a valid spec");
    let header = |x| configure().generate(&source, x).expect("a header");

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("linux/batch.h", header(Output::Uapi)),
        ("batch.h", header(Output::User)),
        ("main.c", include_str!("drivers/request.c").to_owned()),
    ];

    assert_eq!(
        compile(
            compiler,
            std,
            &format!("request-driver-{compiler}{std}"),
            &files
        ),
        (true, String::new())
    );
}

#[test_matrix(["cc", "clang"], ["-std=gnu11", "-std=gnu17"])]
fn the_refusal_driver_is_valid_c(compiler: &str, std: &str) {
    let source =
        Source::parse("specs/batch.yaml", include_str!("request.yaml")).expect("a valid spec");
    let header = |x| configure().generate(&source, x).expect("a header");

    let files = [
        (
            "netlinker.h",
            configure().runtime().expect("a runtime header"),
        ),
        ("linux/batch.h", header(Output::Uapi)),
        ("batch.h", header(Output::User)),
        ("main.c", include_str!("drivers/refuse.c").to_owned()),
    ];

    assert_eq!(
        compile(
            compiler,
            std,
            &format!("refuse-driver-{compiler}{std}"),
            &files
        ),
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

#[test_matrix(["tally", "hush"], ["cc", "clang"], ["-std=gnu11", "-std=gnu17"])]
fn the_module_drivers_are_valid_c(driver: &str, compiler: &str, std: &str) {
    let label = format!("{driver}-driver-{compiler}{std}");
    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), &label);

    for x in ["linux", "tally", "hush"] {
        fs::create_dir_all(dir.join(x)).expect("a scratch directory");
    }

    for x in [TALLY, HUSH] {
        from_settings(x)
            .expect("a valid settings file")
            .write(&dir)
            .expect("the headers of the family");
    }

    let source = match driver {
        "tally" => include_str!("drivers/tally.c"),
        _ => include_str!("drivers/hush.c"),
    };

    let files = [("main.c", source.to_owned())];

    assert_eq!(
        compile(compiler, std, &label, &files),
        (true, String::new())
    );
}
