//! What the Rust and the C side do with the inputs on which they differed once
//! or still differ: a NUL inside a string, a string with no NUL, a string that
//! is not UTF-8, and the width of a small `uint`.

use netlinker::{Decode, Error};
use netlinker_fuzz::{
    c::{Reader, Written, reader_put, stock_text},
    reader::{Link, Mode, Peer, SetRequest},
    stock::Texts,
};

const TEXTS: u8 = 5;

fn texts(name: &[u8]) -> Vec<u8> {
    let mut out = vec![];

    netlinker::put(&mut out, 14, name).expect("a short name");
    netlinker::put(&mut out, 15, &[]).expect("an empty blob");

    out
}

#[test]
fn rust_refuses_a_string_with_no_nul() {
    assert_eq!(
        Texts::decode(&texts(b"ab")),
        Err(Error::Unterminated {
            set: "item",
            attr: "name"
        })
    );
}

#[test]
fn c_refuses_a_string_with_no_nul() {
    assert_eq!(stock_text(TEXTS, &texts(b"ab")), None);
}

#[test]
fn rust_refuses_a_string_that_is_not_utf8() {
    assert!(matches!(
        Texts::decode(&texts(b"\xff\0")),
        Err(Error::Utf8 { .. })
    ));
}

#[test]
fn c_reads_a_string_that_is_not_utf8() {
    assert_eq!(
        stock_text(TEXTS, &texts(b"\xff\0")),
        Some("name=sff;blob=b;".into())
    );
}

#[test]
fn rust_refuses_a_string_with_a_nul_inside() {
    assert!(matches!(
        Texts::decode(&texts(b"a\0b\0")),
        Err(Error::Nul { at: 1, .. })
    ));
}

#[test]
fn c_refuses_a_string_with_a_nul_inside() {
    assert_eq!(stock_text(TEXTS, &texts(b"a\0b\0")), None);
}

const UINT_7: [u8; 8] = [8, 0, 11, 0, 7, 0, 0, 0];

fn set() -> Reader<'static> {
    let link = Link {
        id: 0,
        key: &[],
        salt: &[],
        data: &[],
        peer: Peer { id: 0 },
    };

    Reader::Set(SetRequest {
        flag: false,
        mode: Mode::Idle,
        u16: 0,
        id: 0,
        u64: 0,
        s8: 0,
        s16: 0,
        s32: 0,
        s64: 0,
        uint: 7,
        sint: 0,
        port: 0,
        addr: 0,
        name: "",
        label: "",
        blob: &[],
        raw: &[],
        mask: 0,
        link,
        links: vec![],
        tags: vec![],
    })
}

#[test]
fn rust_puts_a_small_uint_in_4_bytes() {
    let mut out = vec![];

    netlinker::put_uint(&mut out, 11, 7).expect("a small attribute");

    assert_eq!(out, UINT_7);
}

#[test]
fn c_puts_a_small_uint_in_4_bytes() {
    let Some(Written::Bytes { bytes, .. }) = reader_put(&set()) else {
        panic!("the C writer puts a set request");
    };

    assert!(bytes.windows(UINT_7.len()).any(|x| x == UINT_7));
}
