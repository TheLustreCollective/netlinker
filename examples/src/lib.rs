//! A small `thermostat` family (`specs/thermostat.yaml`) and the controller
//! `nlctrl` of generic netlink (`specs/nlctrl.yaml`), generated at build time
//! by `build.rs`. Run `cargo run --example client` and
//! `cargo run --example roundtrip` to see them work on any OS,
//! `cargo run --example capture` to record a session and replay it, and
//! `cargo run --example families` to list the families of a Linux kernel.

pub mod thermostat {
    netlinker::include_family!("thermostat");
}

pub mod nlctrl {
    netlinker::include_family!("nlctrl");
}
