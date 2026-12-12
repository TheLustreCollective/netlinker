use crate::text::{
    attrs::align,
    error::{At, Error},
    node::Node,
};

pub(crate) const HEADER: usize = 16;

pub(crate) const ERROR: u16 = 2;
pub(crate) const DONE: u16 = 3;

pub(crate) const CAPPED: u16 = 0x100;
pub(crate) const ACK_TLVS: u16 = 0x200;

const LOW: [(&str, u16); 6] = [
    ("request", 0x1),
    ("multi", 0x2),
    ("ack", 0x4),
    ("echo", 0x8),
    ("dump-intr", 0x10),
    ("dump-filtered", 0x20),
];

const GET: [(&str, u16); 4] = [
    ("dump", 0x300),
    ("root", 0x100),
    ("match", 0x200),
    ("atomic", 0x400),
];

const STATUS_FLAGS: [(&str, u16); 2] = [("capped", CAPPED), ("ack-tlvs", ACK_TLVS)];

pub(crate) struct Header {
    pub(crate) len: u32,
    pub(crate) kind: u16,
    pub(crate) flags: u16,
    pub(crate) seq: u32,
    pub(crate) port: u32,
}

impl Header {
    pub(crate) fn parse(xs: &[u8; HEADER]) -> Self {
        let [
            l0,
            l1,
            l2,
            l3,
            k0,
            k1,
            f0,
            f1,
            s0,
            s1,
            s2,
            s3,
            p0,
            p1,
            p2,
            p3,
        ] = *xs;

        Self {
            len: u32::from_ne_bytes([l0, l1, l2, l3]),
            kind: u16::from_ne_bytes([k0, k1]),
            flags: u16::from_ne_bytes([f0, f1]),
            seq: u32::from_ne_bytes([s0, s1, s2, s3]),
            port: u32::from_ne_bytes([p0, p1, p2, p3]),
        }
    }

    pub(crate) fn write(&self, buf: &mut Vec<u8>) {
        buf.extend(self.len.to_ne_bytes());
        buf.extend(self.kind.to_ne_bytes());
        buf.extend(self.flags.to_ne_bytes());
        buf.extend(self.seq.to_ne_bytes());
        buf.extend(self.port.to_ne_bytes());
    }
}

pub(crate) fn messages(xs: &[u8]) -> impl Iterator<Item = (Header, &[u8])> {
    let mut rest = xs;

    core::iter::from_fn(move || {
        let (head, _) = rest.split_first_chunk::<HEADER>()?;
        let h = Header::parse(head);
        let len = usize::try_from(h.len).ok().filter(|x| *x >= HEADER)?;
        let body = rest.get(HEADER..len)?;

        rest = rest.get(align(len)..).unwrap_or_default();

        Some((h, body))
    })
}

fn flag_table(kind: u16) -> impl Iterator<Item = &'static (&'static str, u16)> {
    let high: &[(&str, u16)] = match kind {
        ERROR | DONE => &STATUS_FLAGS,
        _ => &GET,
    };

    LOW.iter().chain(high)
}

fn flag_names(kind: u16, flags: u16) -> Node {
    let mut left = flags;
    let mut names = vec![];

    for (name, bits) in flag_table(kind) {
        if left & bits == *bits {
            names.push(Node::key(name));

            left &= !bits;
        }
    }

    if left != 0 {
        names.push(Node::Int(left.into()));
    }

    Node::List(names)
}

pub(crate) fn flag_bits(kind: u16, x: Option<&Node>, at: &At<'_>) -> Result<u16, Error> {
    let at = at.key("flags");

    x.map_or(Ok(&[][..]), |x| x.list(&at))?
        .iter()
        .try_fold(0, |acc, x| {
            let bits = match x {
                Node::Str(name) => flag_table(kind)
                    .find(|(x, _)| x == name)
                    .map(|(_, bits)| *bits)
                    .ok_or_else(|| Error::UnknownFlag {
                        at: at.place(),
                        name: name.clone(),
                    })?,
                x => x.number::<u16>(&at, "a flag")?,
            };

            Ok(acc | bits)
        })
}

pub(crate) fn head_keys(map: &mut Vec<(Node, Node)>, h: &Header, port: u32) {
    if h.flags != 0 {
        map.push((Node::key("flags"), flag_names(h.kind, h.flags)));
    }

    map.push((Node::key("seq"), Node::Int(h.seq.into())));

    if h.port != port {
        map.push((Node::key("port"), Node::Int(h.port.into())));
    }
}
