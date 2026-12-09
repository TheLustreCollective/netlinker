//! Holds: for each request of the `reader` family, the Rust writer and the C
//! writer put the same bytes, and the C `_size` is at least what C puts.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::Encode;
use netlinker_fuzz::c::{LIMIT, Reader, Written, reader_put};

const UINT: u16 = 11;
const SINT: u16 = 12;

/// The Rust bytes with each `uint` and `sint` of the set in the 8-byte form
/// that the C writer always puts: the Rust writer puts 4 bytes when the value
/// fits, and a reader takes both.
fn widened(mut x: &[u8]) -> Vec<u8> {
    let mut out = vec![];

    while let Some((&[l0, l1, t0, t1], rest)) = x.split_first_chunk::<4>() {
        let len = usize::from(u16::from_ne_bytes([l0, l1]));
        let kind = u16::from_ne_bytes([t0, t1]);
        let (payload, after) = rest.split_at((len.max(4) - 4).next_multiple_of(4).min(rest.len()));

        let wide = match (kind, <[u8; 4]>::try_from(payload)) {
            (UINT, Ok(y)) => Some(u64::from(u32::from_ne_bytes(y)).to_ne_bytes()),
            (SINT, Ok(y)) => Some(i64::from(i32::from_ne_bytes(y)).to_ne_bytes()),
            _ => None,
        };

        match wide {
            Some(wide) => {
                out.extend_from_slice(&12_u16.to_ne_bytes());
                out.extend_from_slice(&kind.to_ne_bytes());
                out.extend_from_slice(&wide);
            }
            None => {
                out.extend_from_slice(&[l0, l1, t0, t1]);
                out.extend_from_slice(payload);
            }
        }

        x = after;
    }

    out
}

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

    let rust = widened(&rust(&x));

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
