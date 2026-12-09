//! Holds: the generated readers of each fixture family give a record or a
//! typed error for any payload, never panic, and size no buffer by a length.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::Decode;
use netlinker_fixtures::{decoded, lenient, nlctrl, relay, stock, strict, tuned};
use netlinker_fuzz::bounded;

macro_rules! readers {
    ($($t:ty),* ; $($more:expr),*) => {
        &[$(|x: &[u8]| _ = <$t as Decode>::decode(x),)* $($more),*]
    };
}

const READERS: &[fn(&[u8])] = readers![
    strict::Get, strict::Link, strict::Stat, strict::PeerDo, strict::PeerDump,
    lenient::Stat, decoded::Stat, tuned::Get, tuned::Peer, tuned::Status,
    relay::Get, relay::Via, relay::Wire, relay::Radio, nlctrl::Getfamily,
    stock::Widths, stock::Varied, stock::States, stock::Flags, stock::Texts,
    stock::Orders, stock::Owners, stock::Optionals, stock::Routes, stock::Lists,
    stock::Get, stock::Counters, stock::Shelf, stock::Owner, stock::Counter, ();
    |x| _ = relay::Get::decode(x).and_then(|x| relay::ViaOneOf::try_from(x.via)),
    |x| _ = stock::Route::decode(x).and_then(stock::RouteOneOf::try_from)
];

fuzz_target!(|data: &[u8]| {
    let Some((pick, payload)) = data.split_first() else {
        return;
    };

    if let Some(read) = READERS.get(usize::from(*pick) % READERS.len()) {
        bounded(data.len(), 16, || read(payload));
    }
});
