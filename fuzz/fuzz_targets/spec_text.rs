//! Holds: for any spec text, the Rust generator and each C generator give
//! code or a typed error with a message, and never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker_build::{
    configure,
    settings::{C, Records},
    spec::Spec,
};
use netlinker_c::{Output, Source, configure_with};
use netlinker_fuzz::told;

const OUTPUTS: [Output; 5] = [
    Output::Uapi,
    Output::Policy,
    Output::Family,
    Output::Reply,
    Output::User,
];

fuzz_target!(|text: &str| {
    if let Some(spec) = told(text.parse::<Spec>()) {
        told(configure().generate(&spec));
    }

    if let Some(source) = told(Source::parse("fuzz.yaml", text)) {
        let c = configure_with(&Records::default(), &C::default());

        for x in OUTPUTS {
            told(c.generate(&source, x));
        }
    }
});
