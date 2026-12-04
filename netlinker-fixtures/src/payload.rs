use crate::strict::{Get, SetRequest};
use netlinker::{Encode, put};

pub fn one(kind: u16, f: impl FnOnce(&mut Vec<u8>, u16)) -> Vec<u8> {
    let mut buf = vec![];

    f(&mut buf, kind);

    buf
}

pub fn raw(kind: u16, payload: &[u8]) -> Vec<u8> {
    one(kind, |b, k| put(b, k, payload).expect("a short payload"))
}

pub fn encoded(x: &impl Encode) -> Vec<u8> {
    let mut buf = vec![];

    x.encode(&mut buf).expect("an encodable record");

    buf
}

pub fn attributes(x: &impl Encode) -> Vec<Vec<u8>> {
    let buf = encoded(x);
    let mut rest = buf.as_slice();
    let mut xs = vec![];

    while let [l0, l1, ..] = *rest {
        let len = usize::from(u16::from_ne_bytes([l0, l1])).next_multiple_of(4);
        let (x, tail) = rest.split_at(len.clamp(4, rest.len()));

        xs.push(x.to_vec());
        rest = tail;
    }

    xs
}

impl<'a> From<&Get<'a>> for SetRequest<'a> {
    fn from(x: &Get<'a>) -> Self {
        Self {
            id: x.id,
            mode: x.mode,
            online: x.online,
            port: x.port,
            size: x.size,
            delta: x.delta,
            addr: x.addr.clone(),
            alias: x.alias.clone(),
            link: x.link.clone(),
        }
    }
}
