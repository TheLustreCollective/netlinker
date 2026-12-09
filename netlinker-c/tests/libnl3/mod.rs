use netlinker_c::{Output, Source, configure};
use netlinker_fixtures::scratch;
use std::{fs, process::Command};

fn libnl() -> Vec<String> {
    let x = Command::new("pkg-config")
        .args(["--cflags", "--libs", "libnl-genl-3.0"])
        .output()
        .expect("pkg-config runs");

    String::from_utf8(x.stdout)
        .expect("pkg-config writes text")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn headers(family: &str, spec: &str) -> [(String, String); 2] {
    let source = Source::parse(format!("specs/{family}.yaml"), spec).expect("a valid spec");
    let header = |x| configure().generate(&source, x).expect("a header");

    [
        (format!("linux/{family}.h"), header(Output::Uapi)),
        (format!("{family}.h"), header(Output::User)),
    ]
}

pub(crate) fn run(
    name: &str,
    families: &[(&str, &str)],
    files: &[(&str, String)],
    args: &[&str],
) -> String {
    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), &format!("linux-{name}"));

    let runtime = (
        "netlinker.h".to_owned(),
        configure().runtime().expect("a runtime header"),
    );

    for (name, text) in [runtime]
        .into_iter()
        .chain(
            families
                .iter()
                .flat_map(|(family, spec)| headers(family, spec)),
        )
        .chain(
            files
                .iter()
                .map(|(name, text)| ((*name).to_owned(), text.clone())),
        )
    {
        let path = dir.join(name);

        fs::create_dir_all(path.parent().expect("a file in the scratch directory"))
            .expect("a scratch directory");
        fs::write(path, text).expect("a scratch file");
    }

    let program = dir.join("driver");

    let build = Command::new("cc")
        .args(["-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror"])
        .arg(format!("-I{}", dir.display()))
        .arg(dir.join("main.c"))
        .arg("-o")
        .arg(&program)
        .args(libnl())
        .output()
        .expect("the C compiler runs");

    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let x = Command::new(&program)
        .args(args)
        .output()
        .expect("the driver runs");

    assert!(x.status.success(), "{}", String::from_utf8_lossy(&x.stderr));

    String::from_utf8(x.stdout).expect("the driver writes text")
}
