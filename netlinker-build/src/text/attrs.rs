use crate::{
    resolve::{Resolved, Set},
    spec::Extension,
    text::{
        error::{At, Error, Part},
        int::U32,
        kind::Kind,
        node::Node,
    },
};

const HEADER: usize = 4;
const NESTED: u16 = 0x8000;
const NUMBER: u16 = 0x3fff;
const NO_NESTED_BIT: &str = "no-nested-bit";

pub(crate) const fn align(len: usize) -> usize {
    len.saturating_add(3) & !3
}

pub(crate) trait Keys<'a, X: Extension + 'a> {
    fn by_number(&self, number: u16) -> Option<(Node, Kind<'a, X>)>;

    fn by_key(&self, key: &Node, at: &At<'_>) -> Result<(u16, Kind<'a, X>), Error>;

    fn encode_item(&self, x: &Node, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        if let Node::Str(_) = x {
            buf.extend(x.bytes(at)?);

            return Ok(());
        }

        let (key, value) = x.one(at)?;
        let name = key.to_string();
        let at = at.key(&name);

        let (number, kind) = self.by_key(key, &at)?;

        let (value, flag) = match (kind.nests(), value) {
            (true, Node::Map(xs)) => match xs.as_slice() {
                [(Node::Str(k), inner)] if k == NO_NESTED_BIT => (inner, 0),
                _ => (value, NESTED),
            },
            (true, _) => (value, NESTED),
            (false, _) => (value, 0),
        };

        let mut payload = vec![];

        kind.encode(value, &at, &mut payload)?;

        let len = payload.len() + HEADER;
        let len = u16::try_from(len).map_err(|_| at.too_long(len, usize::from(u16::MAX)))?;

        buf.extend(len.to_ne_bytes());
        buf.extend((number | flag).to_ne_bytes());
        buf.extend(payload);
        buf.resize(align(buf.len()), 0);

        Ok(())
    }

    fn encode_list(&self, x: &Node, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        x.list(at)?
            .iter()
            .try_for_each(|x| self.encode_item(x, at, buf))
    }
}

fn item<'a, X: Extension + 'a>(
    keys: &dyn Keys<'a, X>,
    kind: u16,
    payload: &[u8],
    unit: &[u8],
    depth: usize,
) -> Node {
    let marked = kind & NESTED != 0;

    keys.by_number(kind & NUMBER)
        .and_then(|(key, kind)| {
            let value = match (kind.nests(), marked, kind.decode(payload, depth)?) {
                (true, false, x) => Node::Map(vec![(Node::key(NO_NESTED_BIT), x)]),
                (_, _, x) => x,
            };

            Some(Node::Map(vec![(key, value)]))
        })
        .filter(|x| {
            let mut buf = vec![];

            keys.encode_item(x, &At::new(Part::Document), &mut buf)
                .is_ok()
                && buf == unit
        })
        .unwrap_or_else(|| Node::hex(unit))
}

pub(crate) fn list<'a, X: Extension + 'a>(keys: &dyn Keys<'a, X>, xs: &[u8], depth: usize) -> Node {
    let mut items = vec![];
    let mut rest = xs;

    while let Some(([l0, l1, t0, t1], _)) = rest.split_first_chunk::<HEADER>() {
        let len = usize::from(u16::from_ne_bytes([*l0, *l1]));

        let Some(payload) = rest.get(HEADER..len).filter(|_| len >= HEADER) else {
            break;
        };

        let (unit, next) = rest.split_at(align(len).min(rest.len()));

        items.push(item(
            keys,
            u16::from_ne_bytes([*t0, *t1]),
            payload,
            unit,
            depth,
        ));

        rest = next;
    }

    if !rest.is_empty() {
        items.push(Node::hex(rest));
    }

    Node::List(items)
}

pub(crate) struct Named<'a, X: Extension + 'a> {
    r: &'a Resolved<'a, X>,
    set: &'a Set<'a, X>,
}

impl<'a, X: Extension + 'a> Named<'a, X> {
    pub(crate) const fn new(r: &'a Resolved<'a, X>, set: &'a Set<'a, X>) -> Self {
        Self { r, set }
    }
}

impl<'a, X: Extension + 'a> Keys<'a, X> for Named<'a, X> {
    fn by_number(&self, number: u16) -> Option<(Node, Kind<'a, X>)> {
        let x = self.set.attributes().find(|x| x.value == number)?;

        Kind::of(self.r, x).map(|kind| (Node::key(&x.spec.name), kind))
    }

    fn by_key(&self, key: &Node, at: &At<'_>) -> Result<(u16, Kind<'a, X>), Error> {
        let name = key.str(at)?;

        let x = self
            .set
            .attribute(name)
            .ok_or_else(|| Error::UnknownAttribute {
                at: at.place(),
                set: self.set.spec.name.clone(),
                name: name.to_owned(),
            })?;

        let kind = Kind::of(self.r, x).ok_or_else(|| Error::NoTextForm {
            at: at.place(),
            name: name.to_owned(),
        })?;

        Ok((x.value, kind))
    }
}

pub(crate) struct Unnamed<'a> {
    pub(crate) family: &'a str,
}

impl<'a, X: Extension + 'a> Keys<'a, X> for Unnamed<'_> {
    fn by_number(&self, _: u16) -> Option<(Node, Kind<'a, X>)> {
        None
    }

    fn by_key(&self, key: &Node, at: &At<'_>) -> Result<(u16, Kind<'a, X>), Error> {
        Err(Error::NoSpec {
            at: at.place(),
            family: self.family.to_owned(),
            name: key.to_string(),
        })
    }
}

pub(crate) struct Index<'k, 'a, X: Extension + 'a>(pub(crate) &'k Kind<'a, X>);

impl<'a, X: Extension + 'a> Keys<'a, X> for Index<'_, 'a, X> {
    fn by_number(&self, number: u16) -> Option<(Node, Kind<'a, X>)> {
        Some((Node::Int(number.into()), self.0.clone()))
    }

    fn by_key(&self, key: &Node, at: &At<'_>) -> Result<(u16, Kind<'a, X>), Error> {
        let number = key.number::<u16>(at, "an index")?;

        if number > NUMBER {
            return Err(Error::OutOfRange {
                at: at.place(),
                value: number.into(),
                kind: "an index",
            });
        }

        Ok((number, self.0.clone()))
    }
}

pub(crate) struct ExtAck;

impl ExtAck {
    fn kind<'a, X: Extension + 'a>(number: u16) -> Option<(&'static str, Kind<'a, X>)> {
        Some(match number {
            1 => ("msg", Kind::Str),
            2 => ("offset", Kind::Int(U32)),
            3 => ("cookie", Kind::Bytes),
            4 => ("policy", Kind::Bytes),
            5 => ("missing-type", Kind::Int(U32)),
            6 => ("missing-nest", Kind::Int(U32)),
            _ => return None,
        })
    }
}

impl<'a, X: Extension + 'a> Keys<'a, X> for ExtAck {
    fn by_number(&self, number: u16) -> Option<(Node, Kind<'a, X>)> {
        Self::kind(number).map(|(name, kind)| (Node::key(name), kind))
    }

    fn by_key(&self, key: &Node, at: &At<'_>) -> Result<(u16, Kind<'a, X>), Error> {
        let name = key.str(at)?;

        (1..=6)
            .find_map(|n| {
                Self::kind(n)
                    .filter(|(x, _)| *x == name)
                    .map(|(_, kind)| (n, kind))
            })
            .ok_or_else(|| Error::UnknownAttribute {
                at: at.place(),
                set: "extended ack".to_owned(),
                name: name.to_owned(),
            })
    }
}
