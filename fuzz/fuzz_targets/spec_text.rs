//! Holds: for any spec text, the Rust generator and each C generator give
//! code or a typed error, and never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker_build::{
    configure,
    settings::{C, Records},
    spec::Spec,
};
use netlinker_c::{Output, Source, configure_with};

const OUTPUTS: [Output; 5] = [
    Output::Uapi,
    Output::Policy,
    Output::Family,
    Output::Reply,
    Output::User,
];

fuzz_target!(|text: &str| {
    if let Ok(spec) = text.parse::<Spec>() {
        _ = configure().generate(&spec);
    }

    if let Ok(source) = Source::parse("fuzz.yaml", text) {
        let c = configure_with(&Records::default(), &C::default());

        for x in OUTPUTS {
            _ = c.generate(&source, x);
        }
    }
});
