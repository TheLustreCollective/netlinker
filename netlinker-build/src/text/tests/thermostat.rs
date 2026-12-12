use crate::{
    spec::Spec,
    text::{
        tests::{attr, control, string},
        to_capture,
    },
};
use netlinker_fixtures::{
    capture::{RECEIVED, capture},
    datagram::message,
};

const THERMOSTAT: &str = include_str!("thermostat.yaml");
const ID: u16 = 0x1e;

pub(super) fn specs() -> Vec<Spec> {
    vec![THERMOSTAT.parse().unwrap()]
}

pub(super) fn head(zone: u16) -> Vec<u8> {
    [&zone.to_be_bytes()[..], &[0, 0]].concat()
}

pub(super) fn sample() -> Vec<u8> {
    [
        &[7][..],
        &13_u16.to_ne_bytes(),
        &86_400_u32.to_ne_bytes(),
        &(1_u64 << 40).to_ne_bytes(),
        &(-3_i8).to_ne_bytes(),
        &(-300_i16).to_ne_bytes(),
        &(-70_000_i32).to_ne_bytes(),
        &(-(1_i64 << 40)).to_ne_bytes(),
    ]
    .concat()
}

pub(super) fn span(low: i16, high: i16) -> Vec<u8> {
    [&low.to_le_bytes()[..], &high.to_be_bytes()].concat()
}

pub(super) fn thermostat(command: u8, flags: u16, body: &[&[u8]]) -> Vec<u8> {
    message(
        ID,
        flags,
        1,
        &[&[command, 1, 0, 0][..], &body.concat()].concat(),
    )
}

pub(super) fn after_lookup(entries: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let lookup = control(
        1,
        0,
        1,
        &[string(2, "thermostat"), attr(1, &ID.to_ne_bytes())],
    );

    capture(&[&[(RECEIVED, lookup)][..], entries].concat())
}

pub(super) fn sent_error(command: &str, rest_of_message: &str) -> String {
    let text = format!(
        "netlinker-capture: 1\nfamilies:\n  thermostat: 30\nentries:\n  - sent:\n      - {{ family: thermostat, command: {command}, seq: 1, {rest_of_message} }}"
    );

    to_capture(&text, &specs()).unwrap_err().to_string()
}
