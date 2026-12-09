//! Holds: for any settings text next to a spec of the repo, the Rust generator
//! and each C generator give code or a typed error with a message, and never
//! panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker_build::{
    settings::{File, from_settings},
    spec::Strict,
};
use netlinker_c::{Output, Source, configure_with};
use netlinker_fuzz::told;
use std::{fs, path::PathBuf, sync::LazyLock};

const SPECS: [(&str, &str); 4] = [
    (
        "stock.yaml",
        include_str!("../../netlinker-c/tests/reply/stock.yaml"),
    ),
    (
        "reader.yaml",
        include_str!("../../netlinker-c/tests/reader.yaml"),
    ),
    (
        "gadget.yaml",
        include_str!("../../netlinker-fixtures/gadget/gadget.yaml"),
    ),
    (
        "relay.yaml",
        include_str!("../../netlinker-fixtures/relay/relay.yaml"),
    ),
];

const OUTPUTS: [Output; 5] = [
    Output::Uapi,
    Output::Policy,
    Output::Family,
    Output::Reply,
    Output::User,
];

static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!("netlinker-fuzz-{}", std::process::id()));

    fs::create_dir_all(&dir).expect("a temporary directory");

    for (name, text) in SPECS {
        fs::write(dir.join(name), text).expect("a copy of a spec");
    }

    dir
});

fuzz_target!(|text: &str| {
    let path = DIR.join("fuzz.settings.yaml");

    fs::write(&path, text).expect("the settings text");

    let Some(file) = told(File::read(&path)) else {
        return;
    };

    let Some((_, spec)) = SPECS
        .iter()
        .find(|(name, _)| file.spec.as_os_str() == *name)
    else {
        return;
    };

    if let Some(x) = told(from_settings(&path)) {
        told(x.out_dir(DIR.as_path()).compile::<Strict>());
    }

    if let Some(source) = told(Source::parse("fuzz.yaml", spec)) {
        let c = configure_with(&file.records, &file.c);

        for x in OUTPUTS {
            told(c.generate(&source, x));
        }
    }
});
