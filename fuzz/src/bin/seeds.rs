//! Writes the seed corpus of each fuzz target to `seeds/<target>/` from the
//! records, specs and settings of the repository.

use arbitrary::{Arbitrary, Unstructured};
use netlinker::Encode;
use netlinker_fixtures::{
    datagram::{DONE, ERROR, generic, message},
    device, encoded, raw,
};
use netlinker_fuzz::stock;
use std::{fs, path::Path};

const FAMILY: u16 = 0x20;
const CTRL: u16 = 0x10;
const MULTI: u16 = 0x2;
const ACK_TLVS: u16 = 0x200;

const SPECS: [(&str, &str); 7] = [
    (
        "stock",
        include_str!("../../../netlinker-c/tests/reply/stock.yaml"),
    ),
    (
        "reader",
        include_str!("../../../netlinker-c/tests/reader.yaml"),
    ),
    (
        "request",
        include_str!("../../../netlinker-c/tests/request.yaml"),
    ),
    (
        "kernel",
        include_str!("../../../netlinker-c/tests/kernel.yaml"),
    ),
    (
        "gadget",
        include_str!("../../../netlinker-fixtures/gadget/gadget.yaml"),
    ),
    (
        "relay",
        include_str!("../../../netlinker-fixtures/relay/relay.yaml"),
    ),
    (
        "thermostat",
        include_str!("../../../examples/specs/thermostat.yaml"),
    ),
];

const SETTINGS: [(&str, &str); 3] = [
    (
        "stock",
        include_str!("../../../netlinker-c/tests/reply/stock.settings.yaml"),
    ),
    (
        "gadget",
        include_str!("../../../netlinker-fixtures/gadget/gadget.settings.yaml"),
    ),
    (
        "every",
        "spec: stock.yaml\nrecords:\n  optional: [owner.alias]\nrust:\n  build-server: true\nc:\n  push: [lists.tag]\n",
    ),
];

const PATTERNS: [&[u8]; 4] = [&[0; 256], &[0xff; 256], &[0x80; 256], &[0x55; 256]];

/// Each datagram of a script with its 16-bit little-endian length before it.
fn script(datagrams: &[Vec<u8>]) -> Vec<u8> {
    datagrams
        .iter()
        .flat_map(|x| {
            let len = u16::try_from(x.len()).expect("a short datagram");

            [&len.to_le_bytes()[..], x].concat()
        })
        .collect()
}

fn ack(seq: u32, errno: i32, flags: u16, attrs: &[u8]) -> Vec<u8> {
    let request = message(FAMILY, 0, seq, &[]);

    message(
        ERROR,
        flags,
        seq,
        &[&errno.to_ne_bytes()[..], &request, attrs].concat(),
    )
}

fn wire() -> Vec<(String, Vec<u8>)> {
    let get = encoded(&device());
    let family = [raw(1, &FAMILY.to_ne_bytes()), raw(2, b"gadget\0")].concat();

    vec![
        (
            "family".into(),
            [&[0][..], &script(&[generic(CTRL, 0, 1, &family)])].concat(),
        ),
        (
            "call".into(),
            [
                &[1][..],
                &script(&[generic(FAMILY, 0, 1, &get), ack(1, 0, 0, &[])]),
            ]
            .concat(),
        ),
        (
            "dump".into(),
            [
                &[0xff][..],
                &script(&[
                    generic(FAMILY, MULTI, 1, &get),
                    generic(FAMILY, MULTI, 1, &get),
                    message(DONE, MULTI, 1, &0_i32.to_ne_bytes()),
                ]),
            ]
            .concat(),
        ),
        (
            "refused".into(),
            [
                &[1][..],
                &script(&[ack(1, -22, ACK_TLVS, &raw(1, b"bad id\0"))]),
            ]
            .concat(),
        ),
    ]
}

/// The records of the `stock` family that `Arbitrary` makes from each pattern,
/// with the pick of the targets that read them.
fn stock() -> Vec<(String, u8, Vec<u8>)> {
    fn one<'a, T: Arbitrary<'a> + Encode>(
        pick: u8,
        name: &str,
        pattern: &'a [u8],
        out: &mut Vec<(String, u8, Vec<u8>)>,
    ) {
        if let Ok(x) = T::arbitrary(&mut Unstructured::new(pattern)) {
            let mut bytes = vec![];

            if x.encode(&mut bytes).is_ok() {
                out.push((name.into(), pick, bytes));
            }
        }
    }

    let mut out = vec![];

    for (n, x) in PATTERNS.iter().enumerate() {
        let name = |what: &str| format!("{what}-{n}");

        one::<stock::Widths>(0, &name("widths"), x, &mut out);
        one::<stock::Varied>(1, &name("varied"), x, &mut out);
        one::<stock::States>(2, &name("states"), x, &mut out);
        one::<stock::Flags>(3, &name("flags"), x, &mut out);
        one::<stock::Texts>(4, &name("texts"), x, &mut out);
        one::<stock::Orders>(5, &name("orders"), x, &mut out);
        one::<stock::Owners>(6, &name("owners"), x, &mut out);
        one::<stock::Optionals>(7, &name("optionals"), x, &mut out);
        one::<stock::Routes>(8, &name("routes"), x, &mut out);
        one::<stock::Lists>(9, &name("lists"), x, &mut out);
        one::<stock::Get>(10, &name("get"), x, &mut out);
        one::<stock::Counters>(11, &name("counters"), x, &mut out);
    }

    out
}

fn picked(offset: u8) -> Vec<(String, Vec<u8>)> {
    stock()
        .into_iter()
        .map(|(name, pick, bytes)| (name, [&[pick + offset][..], &bytes].concat()))
        .collect()
}

fn readers() -> Vec<(String, Vec<u8>)> {
    let mut out = picked(15);

    out.push(("device".into(), [&[0][..], &encoded(&device())].concat()));

    out
}

fn patterns() -> Vec<(String, Vec<u8>)> {
    PATTERNS
        .iter()
        .enumerate()
        .map(|(n, x)| (format!("pattern-{n}"), x.to_vec()))
        .collect()
}

fn texts(xs: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
    xs.iter()
        .map(|(name, x)| ((*name).into(), x.as_bytes().to_vec()))
        .collect()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("seeds");

    let targets = [
        ("wire", wire()),
        ("readers", readers()),
        ("reply_diff", picked(0)),
        ("request_diff", patterns()),
        ("round_trip", patterns()),
        ("spec_text", texts(&SPECS)),
        ("settings_text", texts(&SETTINGS)),
    ];

    for (target, seeds) in targets {
        let dir = root.join(target);

        fs::create_dir_all(&dir).expect("a seed directory");

        for (name, bytes) in seeds {
            fs::write(dir.join(name), bytes).expect("a seed file");
        }
    }
}
