//! The C glue of `c/glue.c` over the generated C user headers.

use crate::reader::{GetDoRequest, GetDumpRequest, Link, Peer, SetRequest};
use std::{
    ffi::{CStr, CString, c_char, c_long},
    marker::PhantomData,
};

const GENL: usize = 4;
const HEADER: usize = 16;
const FAMILY: u16 = 0x20;
const VERSION: u8 = 1;
const FLAGS_SEQ_PORT: usize = 10;
const TEXT_PER_BYTE: usize = 16;
const TEXT_SLACK: usize = 4096;
const OVERFLOW: c_long = -2;

/// The largest attribute length that a C request takes (`NETLINKER_REQUEST`
/// less the two headers).
pub const LIMIT: usize = 32768 - HEADER - GENL;

unsafe extern "C" {
    safe fn fuzz_stock_text(message: Slice<'_, u8>, out: Out<'_>) -> c_long;
    safe fn fuzz_reader_put(x: &Request<'_>, out: Out<'_>) -> Put;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Slice<'a, T> {
    data: *const T,
    len: usize,
    life: PhantomData<&'a [T]>,
}

impl<'a, T> From<&'a [T]> for Slice<'a, T> {
    fn from(x: &'a [T]) -> Self {
        Self {
            data: x.as_ptr(),
            len: x.len(),
            life: PhantomData,
        }
    }
}

#[repr(C)]
struct Out<'a> {
    at: *mut u8,
    cap: usize,
    life: PhantomData<&'a mut [u8]>,
}

impl<'a> From<&'a mut [u8]> for Out<'a> {
    fn from(x: &'a mut [u8]) -> Self {
        Self {
            at: x.as_mut_ptr(),
            cap: x.len(),
            life: PhantomData,
        }
    }
}

#[repr(C)]
struct Text<'a> {
    at: *const c_char,
    life: PhantomData<&'a CStr>,
}

impl<'a> From<&'a CStr> for Text<'a> {
    fn from(x: &'a CStr) -> Self {
        Self {
            at: x.as_ptr(),
            life: PhantomData,
        }
    }
}

fn message(command: u8, payload: &[u8]) -> Option<Vec<u8>> {
    let len = u32::try_from(HEADER + GENL + payload.len()).ok()?;

    Some(
        [
            &len.to_ne_bytes()[..],
            &FAMILY.to_ne_bytes(),
            &[0; FLAGS_SEQ_PORT],
            &[command, VERSION, 0, 0],
            payload,
        ]
        .concat(),
    )
}

const fn text_cap(len: usize) -> usize {
    TEXT_PER_BYTE * len + TEXT_SLACK
}

fn text(n: c_long, mut out: Vec<u8>) -> Option<String> {
    assert_ne!(n, OVERFLOW, "the C text overflows its buffer");

    usize::try_from(n).ok().map(|n| {
        out.truncate(n);

        String::from_utf8_lossy(&out).into_owned()
    })
}

/// The text of the message with `payload` as its attributes, as the C reader of
/// the `stock` family reads it with each nest and list, or `None` when it refuses it.
pub fn stock_text(command: u8, payload: &[u8]) -> Option<String> {
    let message = message(command, payload)?;
    let mut out = vec![0_u8; text_cap(message.len())];
    let n = fuzz_stock_text(message.as_slice().into(), Out::from(out.as_mut_slice()));

    text(n, out)
}

#[repr(C)]
struct LinkC<'a> {
    id: u32,
    key: Slice<'a, u8>,
    salt: Slice<'a, u8>,
    data: Slice<'a, u8>,
    peer: u32,
}

impl<'a> From<&Link<'a>> for LinkC<'a> {
    fn from(x: &Link<'a>) -> Self {
        Self {
            id: x.id,
            key: x.key.into(),
            salt: x.salt.into(),
            data: x.data.into(),
            peer: x.peer.id,
        }
    }
}

#[repr(C)]
struct Set<'a> {
    flag: bool,
    mode: u8,
    u16: u16,
    id: u32,
    u64: u64,
    s8: i8,
    s16: i16,
    s32: i32,
    s64: i64,
    uint: u64,
    sint: i64,
    port: u16,
    addr: u32,
    name: Text<'a>,
    label: Text<'a>,
    blob: Slice<'a, u8>,
    raw: Slice<'a, u8>,
    mask: u32,
    link: LinkC<'a>,
    links: Slice<'a, LinkC<'a>>,
    tags: Slice<'a, u32>,
}

#[repr(u8)]
#[derive(Clone, Copy)]
enum Kind {
    GetDo,
    GetDump,
    Set,
    Reset,
}

#[repr(C)]
struct Request<'a> {
    kind: Kind,
    set: Set<'a>,
}

#[repr(C)]
struct Put {
    size: usize,
    len: c_long,
}

/// What the C writer made of a request.
#[derive(Debug, PartialEq, Eq)]
pub enum Written {
    /// The attribute bytes, and what `_size` said before the put.
    Bytes { size: usize, bytes: Vec<u8> },
    /// `_size` was over [`LIMIT`], so the C client refuses the request.
    TooLarge { size: usize },
    /// The put failed though the size fit.
    Failed,
}

/// One request of the `reader` family, as the C writer gets it.
#[derive(Debug, arbitrary::Arbitrary)]
pub enum Reader<'a> {
    GetDo(GetDoRequest<'a>),
    GetDump(GetDumpRequest<'a>),
    Set(SetRequest<'a>),
    Reset,
}

const NONE: Link<'static> = Link {
    id: 0,
    key: &[],
    salt: &[],
    data: &[],
    peer: Peer { id: 0 },
};

struct Parts<'r, 'a> {
    kind: Kind,
    id: u32,
    name: &'a str,
    label: &'a str,
    link: &'r Link<'a>,
    set: Option<&'r SetRequest<'a>>,
}

fn parts<'r, 'a>(x: &'r Reader<'a>) -> Parts<'r, 'a> {
    let (kind, id, name, label, link, set) = match x {
        Reader::GetDo(x) => (Kind::GetDo, x.id, "", "", &x.link, None),
        Reader::GetDump(x) => (Kind::GetDump, 0, x.name, "", &NONE, None),
        Reader::Set(x) => (Kind::Set, x.id, x.name, x.label, &x.link, Some(x)),
        Reader::Reset => (Kind::Reset, 0, "", "", &NONE, None),
    };

    Parts {
        kind,
        id,
        name,
        label,
        link,
        set,
    }
}

fn request<'a>(
    x: &Parts<'a, 'a>,
    name: &'a CStr,
    label: &'a CStr,
    links: &'a [LinkC<'a>],
) -> Request<'a> {
    let set = x.set;

    Request {
        kind: x.kind,
        set: Set {
            flag: set.is_some_and(|x| x.flag),
            mode: set.map_or(0, |x| u8::from(x.mode)),
            u16: set.map_or(0, |x| x.u16),
            id: x.id,
            u64: set.map_or(0, |x| x.u64),
            s8: set.map_or(0, |x| x.s8),
            s16: set.map_or(0, |x| x.s16),
            s32: set.map_or(0, |x| x.s32),
            s64: set.map_or(0, |x| x.s64),
            uint: set.map_or(0, |x| x.uint),
            sint: set.map_or(0, |x| x.sint),
            port: set.map_or(0, |x| x.port),
            addr: set.map_or(0, |x| x.addr),
            name: name.into(),
            label: label.into(),
            blob: set.map_or(&[][..], |x| x.blob).into(),
            raw: set.map_or(&[][..], |x| x.raw).into(),
            mask: set.map_or(0, |x| x.mask),
            link: x.link.into(),
            links: links.into(),
            tags: set.map_or(&[][..], |x| &x.tags).into(),
        },
    }
}

fn written(put: &Put, mut out: Vec<u8>) -> Written {
    match (put.len, usize::try_from(put.len)) {
        (_, Ok(n)) => {
            out.truncate(n);

            Written::Bytes {
                size: put.size,
                bytes: out,
            }
        }
        (OVERFLOW, Err(_)) => Written::TooLarge { size: put.size },
        (_, Err(_)) => Written::Failed,
    }
}

/// The bytes that the C writer puts for `x`, or `None` when a string of `x`
/// holds a NUL, which a C string cannot.
pub fn reader_put(x: &Reader<'_>) -> Option<Written> {
    let parts = parts(x);
    let name = CString::new(parts.name).ok()?;
    let label = CString::new(parts.label).ok()?;
    let links: Vec<LinkC<'_>> = parts
        .set
        .map_or(vec![], |x| x.links.iter().map(LinkC::from).collect());

    let mut out = vec![0_u8; LIMIT];
    let put = fuzz_reader_put(
        &request(&parts, &name, &label, &links),
        Out::from(out.as_mut_slice()),
    );

    Some(written(&put, out))
}
