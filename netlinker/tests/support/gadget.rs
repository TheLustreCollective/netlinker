use crate::strict::{Get, Link, SetRequest, Stat};
use netlinker::{Nest, put, put_sint, put_str, put_uint};

pub(crate) fn one(kind: u16, f: impl FnOnce(&mut Vec<u8>, u16)) -> Vec<u8> {
    let mut buf = vec![];

    f(&mut buf, kind);

    buf
}

pub(crate) fn raw(kind: u16, payload: &[u8]) -> Vec<u8> {
    one(kind, |b, k| put(b, k, payload).expect("a short payload"))
}

fn text(kind: u16, x: &str) -> Vec<u8> {
    one(kind, |b, k| put_str(b, k, x).expect("a short string"))
}

fn link(kind: u16, x: &Link<'_>) -> Vec<u8> {
    one(kind, |b, k| {
        let nest = Nest::begin(b, k);

        b.extend(text(1, x.peer));
        b.extend(raw(2, &x.speed.to_ne_bytes()));
        nest.end(b).expect("a short nest");
    })
}

pub(crate) fn get(x: &Get<'_>) -> Vec<Vec<u8>> {
    let mut xs = vec![
        raw(2, &x.id.to_ne_bytes()),
        text(3, x.name),
        raw(4, &[u8::from(x.mode)]),
    ];

    if x.online {
        xs.push(raw(5, &[]));
    }

    xs.extend([
        raw(6, &x.port.to_be_bytes()),
        raw(7, &x.counter.to_ne_bytes()),
        raw(8, &x.offset.to_ne_bytes()),
        one(9, |b, k| put_uint(b, k, x.size).expect("a u64")),
        one(10, |b, k| put_sint(b, k, x.delta).expect("an i64")),
        raw(11, &[x.level]),
        raw(12, &x.tilt.to_ne_bytes()),
        raw(13, &x.skew.to_ne_bytes()),
        raw(14, &x.drift.to_ne_bytes()),
        raw(15, &x.caps.to_ne_bytes()),
        raw(16, x.hash),
    ]);
    xs.extend(x.addr.iter().map(|x| raw(17, &x.to_ne_bytes())));
    xs.extend(x.alias.iter().map(|x| text(18, x)));
    xs.push(link(19, &x.link));
    xs.extend(x.history.iter().map(|x| link(20, x)));

    xs
}

pub(crate) fn stat(x: &Stat) -> Vec<Vec<u8>> {
    vec![
        raw(2, &x.id.to_ne_bytes()),
        raw(4, &[u8::from(x.mode)]),
        raw(7, &x.counter.to_ne_bytes()),
    ]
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
