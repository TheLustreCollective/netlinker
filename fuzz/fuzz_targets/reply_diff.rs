//! Holds: the Rust reader of each `stock` reply and the C reader of the same
//! message agree. Where both accept, the records have one text. Where only C
//! accepts, the cause is a check that the C reader leaves to its caller, or the
//! one known difference: C takes a string that is not UTF-8.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker_fuzz::{
    reply::diff,
    shadow::c_view,
    stock::{
        Counters, Flags, Get, Lists, Optionals, Orders, Owners, Routes, States, Texts, Varied,
        Widths,
    },
};

fuzz_target!(|data: &[u8]| {
    let Some((pick, payload)) = data.split_first() else {
        return;
    };

    let view = c_view(payload);

    let agreed = match pick % 12 {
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
    };

    assert_eq!(agreed, Ok(()));
});
