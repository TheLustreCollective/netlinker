//! A small `thermostat` family (`specs/thermostat.yaml`), generated at build
//! time by `build.rs`. Run `cargo run --example client` and
//! `cargo run --example roundtrip` to see it work.

pub mod thermostat {
    netlinker::include_family!("thermostat");
}
