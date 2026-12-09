//! The C glue of `c/glue.c` over the generated C user headers.

use crate::reader::{GetDoRequest, GetDumpRequest, Link, SetRequest};
use std::ffi::{CString, c_char, c_long};

const GENL: usize = 4;
const HEADER: usize = 16;
const FAMILY: u16 = 0x20;

/// The largest attribute length that a C request takes (`NETLINKER_REQUEST`
/// less the two headers).
pub const LIMIT: usize = 32768 - HEADER - GENL;

unsafe extern "C" {
    fn fuzz_stock_text(message: *const u8, at: *mut u8, cap: usize) -> c_long;
    fn fuzz_reader_put(x: *const Request, at: *mut u8, cap: usize) -> Put;
}

/// The text of the message with `payload` as its attributes, as the C reader of
/// the `stock` family reads it with each nest and list, or `None` when it refuses it.
pub fn stock_text(command: u8, payload: &[u8]) -> Option<String> {
    let len = HEADER + GENL + payload.len();
    let mut message = Vec::with_capacity(len);

    message.extend_from_slice(&u32::try_from(len).expect("a short input").to_ne_bytes());
    message.extend_from_slice(&FAMILY.to_ne_bytes());
    message.extend_from_slice(&[0; 10]);
    message.extend_from_slice(&[command, 1, 0, 0]);
    message.extend_from_slice(payload);

    let cap = 16 * len + 4096;
    let mut out = vec![0_u8; cap];

    // SAFETY: the message holds its length in its header, and `out` holds `cap` bytes.
    let n = unsafe { fuzz_stock_text(message.as_ptr(), out.as_mut_ptr(), cap) };

    match n {
        -1 => None,
        n => {
            out.truncate(usize::try_from(n).expect("the text fits its buffer"));

            Some(String::from_utf8(out).expect("the C text is ASCII"))
        }
    }
}

#[repr(C)]
struct Bytes {
    data: *const u8,
    len: usize,
}

impl From<&[u8]> for Bytes {
    fn from(x: &[u8]) -> Self {
        Self {
            data: x.as_ptr(),
            len: x.len(),
        }
    }
}

#[repr(C)]
struct LinkC {
    id: u32,
    key: Bytes,
    salt: Bytes,
    data: Bytes,
    peer: u32,
}

impl From<&Link<'_>> for LinkC {
    fn from(x: &Link<'_>) -> Self {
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
struct Set {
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
    name: *const c_char,
    label: *const c_char,
    blob: Bytes,
    raw: Bytes,
    mask: u32,
    link: LinkC,
    links: *const LinkC,
    nlinks: usize,
    tags: *const u32,
    ntags: usize,
}

#[repr(C)]
struct Request {
    kind: u8,
    set: Set,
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

fn empty() -> Link<'static> {
    Link {
        id: 0,
        key: &[],
        salt: &[],
        data: &[],
        peer: crate::reader::Peer { id: 0 },
    }
}

/// The bytes that the C writer puts for `x`, or `None` when a string of `x`
/// holds a NUL, which a C string cannot.
pub fn reader_put(x: &Reader<'_>) -> Option<Written> {
    let none = empty();

    let (kind, id, name, label, link, set) = match x {
        Reader::GetDo(x) => (0, x.id, "", "", &x.link, None),
        Reader::GetDump(x) => (1, 0, x.name, "", &none, None),
        Reader::Set(x) => (2, x.id, x.name, x.label, &x.link, Some(x)),
        Reader::Reset => (3, 0, "", "", &none, None),
    };

    let name = CString::new(name).ok()?;
    let label = CString::new(label).ok()?;
    let links: Vec<LinkC> = set.map_or(vec![], |x| x.links.iter().map(LinkC::from).collect());
    let tags: &[u32] = set.map_or(&[], |x| &x.tags);

    let request = Request {
        kind,
        set: Set {
            flag: set.is_some_and(|x| x.flag),
            mode: set.map_or(0, |x| u8::from(x.mode)),
            u16: set.map_or(0, |x| x.u16),
            id,
            u64: set.map_or(0, |x| x.u64),
            s8: set.map_or(0, |x| x.s8),
            s16: set.map_or(0, |x| x.s16),
            s32: set.map_or(0, |x| x.s32),
            s64: set.map_or(0, |x| x.s64),
            uint: set.map_or(0, |x| x.uint),
            sint: set.map_or(0, |x| x.sint),
            port: set.map_or(0, |x| x.port),
            addr: set.map_or(0, |x| x.addr),
            name: name.as_ptr(),
            label: label.as_ptr(),
            blob: set.map_or(&[][..], |x| x.blob).into(),
            raw: set.map_or(&[][..], |x| x.raw).into(),
            mask: set.map_or(0, |x| x.mask),
            link: link.into(),
            links: links.as_ptr(),
            nlinks: links.len(),
            tags: tags.as_ptr(),
            ntags: tags.len(),
        },
    };

    let mut out = vec![0_u8; LIMIT];
    // SAFETY: each pointer of the request points into a slice that lives to the
    // end of the call with its count, each string ends with its zero byte, and
    // `out` holds `out.len()` bytes.
    let put = unsafe { fuzz_reader_put(&request, out.as_mut_ptr(), out.len()) };

    Some(match put.len {
        -2 => Written::TooLarge { size: put.size },
        -1 => Written::Failed,
        n => {
            out.truncate(usize::try_from(n).expect("a length"));

            Written::Bytes {
                size: put.size,
                bytes: out,
            }
        }
    })
}
