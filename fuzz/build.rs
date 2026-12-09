use netlinker_build::{
    configure,
    settings::{C, File, Records},
    spec::Spec,
};
use netlinker_c::{Output, Source, configure_with};
use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const ARBITRARY: &str = "#[derive(arbitrary::Arbitrary)]";

const STOCK: &str = "../netlinker-c/tests/reply/stock.settings.yaml";

const READER: &str = "../netlinker-c/tests/reader.yaml";

type Failure = Box<dyn Error>;

fn rust(out: &Path, records: &Records, spec: &Path) -> Result<(), Failure> {
    let parsed: Spec = fs::read_to_string(spec)?.parse()?;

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
        .generate(&parsed)?;

    fs::write(out.join(format!("{}.rs", parsed.name)), code)?;

    Ok(())
}

fn c(out: &Path, records: &Records, c: &C, spec: &Path) -> Result<(), Failure> {
    let source = Source::read(spec)?;
    let builder = configure_with(records, c);
    let name = spec
        .file_stem()
        .and_then(|x| x.to_str())
        .ok_or("a spec file name")?;

    fs::create_dir_all(out.join("linux"))?;

    [
        (format!("linux/{name}.h"), Output::Uapi),
        (format!("{name}_nl_user.h"), Output::User),
    ]
    .into_iter()
    .try_for_each(|(path, x)| -> Result<(), Failure> {
        fs::write(out.join(path), builder.generate(&source, x)?)?;

        Ok(())
    })?;

    fs::write(out.join("netlinker.h"), builder.runtime()?)?;

    Ok(())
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

fn generate(out: &Path, manifest: &Path) -> Result<(), Failure> {
    let stock = File::read(manifest.join(STOCK))?;
    let reader = manifest.join(READER);

    rust(out, &stock.records, &stock.spec_file())?;
    rust(out, &Records::default(), &reader)?;
    c(out, &stock.records, &stock.c, &stock.spec_file())?;
    c(out, &Records::default(), &C::default(), &reader)
}

fn instrument(build: &mut cc::Build) {
    if env::var("CARGO_CFG_SANITIZE").is_ok_and(|x| x.contains("address")) {
        build
            .flag("-fsanitize=address")
            .flag("-mllvm")
            .flag("-asan-guard-against-version-mismatch=0");
    }

    if env::var_os("CARGO_CFG_FUZZING").is_some() {
        build.flag("-fsanitize-coverage=inline-8bit-counters,pc-table,trace-cmp");
    }
}

fn link(build: &mut cc::Build, manifest: &Path, libnl: Option<(Vec<String>, Vec<String>)>) {
    match libnl {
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
}

fn main() -> Result<(), Failure> {
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR")?);
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    generate(&out, &manifest)?;

    let mut build = cc::Build::new();

    build
        .file(manifest.join("c/glue.c"))
        .include(&out)
        .flag("-std=gnu11")
        .warnings_into_errors(true);

    instrument(&mut build);
    link(&mut build, &manifest, libnl());

    build.try_compile("glue")?;

    println!("cargo::rustc-check-cfg=cfg(libnl)");
    println!("cargo::rerun-if-changed=c");
    println!("cargo::rerun-if-changed={STOCK}");
    println!("cargo::rerun-if-changed=../netlinker-c/tests/reply/stock.yaml");
    println!("cargo::rerun-if-changed={READER}");

    Ok(())
}
