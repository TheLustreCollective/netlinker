//! Holds: the Rust reader of each `stock` reply and the C reader of the same
//! message agree. Where both accept, the records have one text. Where only one
//! accepts, the cause is one of the known differences of the two readers.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::{Decode, Encode, Error};
use netlinker_fuzz::{
    c::stock_text,
    canon::{Record, text},
    shadow::c_view,
    stock::{Flags, Get, Lists, Optionals, Orders, Owners, Routes, States, Texts, Varied, Widths},
};

/// The C reader reads a set, not an operation, so it leaves these checks of
/// the Rust reader to its caller; a C string is bytes, so it takes non-UTF-8.
fn c_leaves(x: &Error) -> bool {
    matches!(
        x,
        Error::Missing { .. }
            | Error::Duplicate { .. }
            | Error::Refused { .. }
            | Error::Unknown { .. }
            | Error::Utf8 { .. }
    )
}

/// The Rust text with the bytes that a C string drops at its first NUL.
fn as_c(x: &str) -> String {
    x.replace('~', "")
}

fn diff<'a, T: Decode<'a> + Encode + Record>(command: u8, payload: &[u8], view: &'a [u8]) {
    let c = stock_text(command, payload);

    match (T::decode(view), c) {
        (Ok(x), Some(c)) => assert_eq!(as_c(&text(&x)), c),
        (Ok(x), None) => {
            let mut again = vec![];

            x.encode(&mut again)
                .expect("a record that was read encodes");

            assert_eq!(
                stock_text(command, &again),
                Some(as_c(&text(&x))),
                "C refuses what Rust reads, and the Rust bytes of that record too"
            );
        }
        (Err(x), Some(_)) => assert!(c_leaves(&x), "Rust refuses what C reads: {x}"),
        (Err(_), None) => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((pick, payload)) = data.split_first() else {
        return;
    };

    let view = c_view(payload);

    match pick % 11 {
        0 => diff::<Widths>(1, payload, &view),
        1 => diff::<Varied>(2, payload, &view),
        2 => diff::<States>(3, payload, &view),
        3 => diff::<Flags>(4, payload, &view),
        4 => diff::<Texts>(5, payload, &view),
        5 => diff::<Orders>(6, payload, &view),
        6 => diff::<Owners>(7, payload, &view),
        7 => diff::<Optionals>(8, payload, &view),
        8 => diff::<Routes>(9, payload, &view),
        9 => diff::<Lists>(10, payload, &view),
        _ => diff::<Get>(11, payload, &view),
    }
});
