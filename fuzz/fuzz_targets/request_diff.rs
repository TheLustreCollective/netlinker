//! Holds: for each request of the `reader` family, the Rust writer and the C
//! writer put the same bytes, and the C `_size` is at least what C puts. A
//! request that one side refuses as too long, the other refuses too.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::{Encode, Error};
use netlinker_fuzz::c::{LIMIT, Reader, Written, reader_put};

/// `_size` counts the 8-byte form of the `uint` and the `sint` of a set
/// request, which the writers put in 4 bytes when the value fits.
const WIDE: usize = 2 * 4;

fn rust(x: &Reader<'_>) -> Result<Vec<u8>, Error> {
    let mut out = vec![];

    match x {
        Reader::GetDo(x) => x.encode(&mut out),
        Reader::GetDump(x) => x.encode(&mut out),
        Reader::Set(x) => x.encode(&mut out),
        Reader::Reset => Ok(()),
    }
    .map(|()| out)
}

fuzz_target!(|x: Reader<'_>| {
    let Some(c) = reader_put(&x) else {
        return;
    };

    match (c, rust(&x)) {
        (Written::Bytes { size, bytes }, Ok(rust)) => {
            assert!(
                size >= bytes.len(),
                "_size {size} is less than the {} bytes put",
                bytes.len()
            );
            assert_eq!(bytes, rust);
        }
        (Written::TooLarge { size }, Ok(rust)) => assert!(
            size > LIMIT && rust.len() + WIDE > LIMIT,
            "C refuses {} bytes as too large with _size {size}",
            rust.len()
        ),
        (Written::TooLarge { .. }, Err(Error::TooLong { .. })) => {}
        (c, rust) => panic!("C gives {c:?}, Rust gives {rust:?}"),
    }
});
