//! Holds: for each request of the `reader` family, the Rust writer and the C
//! writer put the same bytes, and the C `_size` is at least what C puts.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::Encode;
use netlinker_fuzz::c::{LIMIT, Reader, Written, reader_put};

fn rust(x: &Reader<'_>) -> Vec<u8> {
    let mut out = vec![];

    let done = match x {
        Reader::GetDo(x) => x.encode(&mut out),
        Reader::GetDump(x) => x.encode(&mut out),
        Reader::Set(x) => x.encode(&mut out),
        Reader::Reset => Ok(()),
    };

    done.expect("the Rust writer puts each request");

    out
}

fuzz_target!(|x: Reader<'_>| {
    let Some(c) = reader_put(&x) else {
        return;
    };

    let rust = rust(&x);

    match c {
        Written::Bytes { size, bytes } => {
            assert!(
                size >= bytes.len(),
                "_size {size} is less than the {} bytes put",
                bytes.len()
            );
            assert_eq!(bytes, rust);
        }
        Written::TooLarge => assert!(
            rust.len() > LIMIT,
            "C refuses {} bytes as too large",
            rust.len()
        ),
        Written::Failed => panic!("the C put failed for {} bytes that fit", rust.len()),
    }
});
