//! Holds: the Rust reader of each `stock` reply and the C reader of the same
//! message agree. Where both accept, the records have one text. Where only C
//! accepts, the cause is a check that the C reader leaves to its caller, or the
//! one known difference: C takes a string that is not UTF-8.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::{Decode, Error};
use netlinker_fuzz::{
    c::stock_text,
    canon::{Record, text},
    shadow::c_view,
    stock::{
        Counters, Flags, Get, Lists, Optionals, Orders, Owners, Routes, States, Texts, Varied,
        Widths,
    },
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

/// The C reader checks each copy of an attribute against its policy, and the
/// C view holds only the last copy, so C may refuse an earlier copy that the
/// Rust reader of the view does not see. The Rust reader of the whole payload
/// refuses that payload too.
fn shadowed<'a, T: Decode<'a>>(payload: &'a [u8]) -> bool {
    T::decode(payload).is_err()
}

fn diff<'a, T: Decode<'a> + Record>(command: u8, payload: &'a [u8], view: &'a [u8]) {
    let c = stock_text(command, payload);

    match (T::decode(view), c) {
        (Ok(x), Some(c)) => assert_eq!(text(&x), c),
        (Ok(x), None) => assert!(
            shadowed::<T>(payload),
            "C refuses what Rust reads: {}",
            text(&x)
        ),
        (Err(x), Some(_)) => assert!(c_leaves(&x), "Rust refuses what C reads: {x}"),
        (Err(_), None) => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((pick, payload)) = data.split_first() else {
        return;
    };

    let view = c_view(payload);

    match pick % 12 {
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
        10 => diff::<Get>(11, payload, &view),
        _ => diff::<Counters>(14, payload, &view),
    }
});
