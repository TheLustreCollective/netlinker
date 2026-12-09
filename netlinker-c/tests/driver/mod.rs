use netlinker_c::{Builder, Output, Source, configure};
use netlinker_fixtures::scratch;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const OPTIONAL: [&str; 8] = [
    "optionals.weight",
    "optionals.note",
    "optionals.extra",
    "optionals.parent",
    "owner.alias",
    "route.wire",
    "route.hops",
    "counter.limit",
];

const PUSH: [&str; 5] = [
    "lists.tag",
    "lists.label",
    "lists.shelf",
    "shelf.bin",
    "counters.counter",
];

const VALUES: &str = "counters.counter";

fn stock() -> Builder {
    OPTIONAL
        .into_iter()
        .fold(configure(), Builder::optional)
        .one_of("route")
        .reply_header("stock_nl_reply.h")
}

fn compile(name: &str, builder: &Builder, args: &[&str]) -> (PathBuf, Vec<u8>) {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let dir = scratch(
        env!("CARGO_TARGET_TMPDIR"),
        &format!("{name}-driver-{}", std::process::id()),
    );

    let source = Source::parse(
        "tests/reply/stock.yaml",
        include_str!("../reply/stock.yaml"),
    )
    .expect("a valid spec");

    for (path, x) in [
        ("linux/stock.h", Output::Uapi),
        ("stock_nl_reply.h", Output::Reply),
        ("stock_nl_family.h", Output::Family),
    ] {
        let path = dir.join(path);

        fs::create_dir_all(path.parent().expect("a parent directory"))
            .expect("a scratch directory");
        fs::write(path, builder.generate(&source, x).expect("a header")).expect("a scratch file");
    }

    let build = Command::new("cc")
        .args(["-std=gnu11", "-pedantic", "-Wall", "-Wextra", "-Werror"])
        .arg(format!("-I{}", dir.display()))
        .arg(format!("-I{}", tests.join("standin").display()))
        .arg(tests.join(format!("drivers/{name}.c")))
        .args(args)
        .current_dir(&dir)
        .output()
        .expect("the C compiler runs");

    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    (dir, build.stdout)
}

fn build(name: &str, builder: &Builder) -> PathBuf {
    compile(name, builder, &["-o", "driver"]).0.join("driver")
}

pub(crate) fn assembly(name: &str) -> String {
    let (_, out) = compile(
        name,
        &stock().push_values(VALUES),
        &["-O2", "-S", "-o", "-"],
    );

    String::from_utf8(out).expect("the C compiler writes text")
}

pub(crate) fn driver() -> &'static Path {
    static DRIVER: OnceLock<PathBuf> = OnceLock::new();

    DRIVER.get_or_init(|| build("reply", &stock()))
}

pub(crate) fn pusher() -> &'static Path {
    static DRIVER: OnceLock<PathBuf> = OnceLock::new();

    DRIVER.get_or_init(|| build("push", &PUSH.into_iter().fold(stock(), Builder::push)))
}

pub(crate) fn valuer() -> &'static Path {
    static DRIVER: OnceLock<PathBuf> = OnceLock::new();

    DRIVER.get_or_init(|| build("values", &stock().push_values(VALUES)))
}

pub(crate) fn drive(driver: &Path, case: &str, room: usize, strict: bool) -> String {
    let x = Command::new(driver)
        .args([case, &room.to_string(), &u8::from(strict).to_string()])
        .output()
        .expect("the driver runs");

    assert!(x.status.success(), "the driver does not know `{case}`");

    String::from_utf8(x.stdout).expect("the driver writes text")
}
