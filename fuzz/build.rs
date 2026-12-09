use netlinker_build::{
    configure,
    settings::{C, File, Records},
    spec::Spec,
};
use netlinker_c::{Output, Source, configure_with};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const ARBITRARY: &str = "#[derive(arbitrary::Arbitrary)]";

const STOCK: &str = "../netlinker-c/tests/reply/stock.settings.yaml";

const READER: &str = "../netlinker-c/tests/reader.yaml";

fn rust(out: &Path, records: &Records, spec: &Path) {
    let text = fs::read_to_string(spec).expect("the spec reads");
    let parsed: Spec = text.parse().expect("the spec parses");

    let builder = records
        .optional
        .iter()
        .fold(configure(), |b, x| b.optional(x));
    let builder = records
        .optional_request
        .iter()
        .fold(builder, |b, x| b.optional_request(x));
    let builder = records
        .optional_reply
        .iter()
        .fold(builder, |b, x| b.optional_reply(x));
    let builder = records.one_of.iter().fold(builder, |b, x| b.one_of(x));

    let code = builder
        .build_client(false)
        .build_server(true)
        .type_attribute(".", ARBITRARY)
        .generate(&parsed)
        .expect("the Rust code generates");

    fs::write(out.join(format!("{}.rs", parsed.name)), code).expect("the Rust code writes");
}

fn c(out: &Path, records: &Records, c: &C, spec: &Path) {
    let source = Source::read(spec).expect("the spec reads");
    let builder = configure_with(records, c);
    let name = spec
        .file_stem()
        .and_then(|x| x.to_str())
        .expect("a spec file name");

    fs::create_dir_all(out.join("linux")).expect("the include directory");

    for (path, x) in [
        (format!("linux/{name}.h"), Output::Uapi),
        (format!("{name}_nl_user.h"), Output::User),
    ] {
        let text = builder
            .generate(&source, x)
            .expect("the C header generates");

        fs::write(out.join(path), text).expect("the C header writes");
    }

    fs::write(
        out.join("netlinker.h"),
        builder.runtime().expect("the runtime"),
    )
    .expect("the runtime writes");
}

fn libnl() -> Option<(Vec<String>, Vec<String>)> {
    let run = |arg: &str| {
        Command::new("pkg-config")
            .args([arg, "libnl-genl-3.0"])
            .output()
            .ok()
            .filter(|x| x.status.success())
            .map(|x| {
                String::from_utf8_lossy(&x.stdout)
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
    };

    Some((run("--cflags")?, run("--libs")?))
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let stock = File::read(manifest.join(STOCK)).expect("the stock settings read");
    let reader = manifest.join(READER);

    rust(&out, &stock.records, &stock.spec_file());
    rust(&out, &Records::default(), &reader);
    c(&out, &stock.records, &stock.c, &stock.spec_file());
    c(&out, &Records::default(), &C::default(), &reader);

    let mut build = cc::Build::new();

    build
        .file(manifest.join("c/glue.c"))
        .include(&out)
        .flag("-std=gnu11")
        .warnings_into_errors(true);

    if env::var("CARGO_CFG_SANITIZE").is_ok_and(|x| x.contains("address")) {
        build
            .flag("-fsanitize=address")
            .flag("-mllvm")
            .flag("-asan-guard-against-version-mismatch=0");
    }

    if env::var_os("CARGO_CFG_FUZZING").is_some() {
        build.flag("-fsanitize-coverage=inline-8bit-counters,pc-table,trace-cmp");
    }

    match libnl() {
        Some((cflags, libs)) => {
            for x in cflags {
                build.flag(&x);
            }

            for x in libs {
                match x.strip_prefix("-l") {
                    Some(lib) => println!("cargo::rustc-link-lib={lib}"),
                    None => println!("cargo::rustc-link-arg={x}"),
                }
            }

            println!("cargo::rustc-cfg=libnl");
        }
        None => {
            build
                .include(manifest.join("../netlinker-c/tests/stub"))
                .file(manifest.join("c/standin.c"));
        }
    }

    build.compile("glue");

    println!("cargo::rustc-check-cfg=cfg(libnl)");
    println!("cargo::rerun-if-changed=c");
    println!("cargo::rerun-if-changed={STOCK}");
    println!("cargo::rerun-if-changed=../netlinker-c/tests/reply/stock.yaml");
    println!("cargo::rerun-if-changed={READER}");
}
