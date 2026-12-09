//! Holds: each reply record of the `stock` and `reader` families that the Rust
//! writer puts, the Rust reader reads back as the same record. The proptest of
//! the fixtures covers the gadget family; these families add one-of, optional
//! nests, lists of nests and each integer width.
#![no_main]

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use netlinker::{Decode, Encode, Error};
use netlinker_fuzz::{reader, stock};

macro_rules! records {
    ($($v:ident($t:ty) = $p:path),* $(,)?) => {
        #[derive(Arbitrary, Debug)]
        enum Record<'a> {
            $($v($t)),*
        }

        fn check(x: &Record<'_>) {
            match x {
                $(Record::$v(x) => {
                    let mut bytes = vec![];

                    if x.encode(&mut bytes).is_ok() {
                        match <$p>::decode(&bytes) {
                            Err(Error::Nul { .. }) => {}
                            y => assert_eq!(y.as_ref(), Ok(x)),
                        }
                    }
                })*
            }
        }
    };
}

records! {
    Widths(stock::Widths) = stock::Widths,
    Varied(stock::Varied) = stock::Varied,
    States(stock::States) = stock::States,
    Flags(stock::Flags) = stock::Flags,
    Texts(stock::Texts<'a>) = stock::Texts,
    Orders(stock::Orders) = stock::Orders,
    Owners(stock::Owners<'a>) = stock::Owners,
    Optionals(stock::Optionals<'a>) = stock::Optionals,
    Routes(stock::Routes) = stock::Routes,
    Lists(stock::Lists<'a>) = stock::Lists,
    Get(stock::Get<'a>) = stock::Get,
    GetDo(reader::GetDo<'a>) = reader::GetDo,
    GetDump(reader::GetDump<'a>) = reader::GetDump,
}

fuzz_target!(|x: Record<'_>| check(&x));
