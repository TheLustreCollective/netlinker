use crate::{
    resolve::Resolved,
    spec::{AttrType, ByteOrder, Definition, DefinitionType, Extension, MemberType},
    text::{
        error::{At, Error},
        node::Node,
    },
};

#[derive(Clone, Copy)]
pub(crate) enum Order {
    Native,
    Big,
    Little,
}

#[derive(Clone, Copy)]
pub(crate) enum Names<'a> {
    Plain,
    Enum(&'a Definition),
    Flags(&'a Definition),
}

#[derive(Clone, Copy)]
pub(crate) struct Int<'a> {
    pub(crate) width: usize,
    pub(crate) signed: bool,
    pub(crate) order: Order,
    pub(crate) names: Names<'a>,
    pub(crate) kind: &'static str,
}

pub(crate) const U32: Int<'static> = Int {
    width: 4,
    signed: false,
    order: Order::Native,
    names: Names::Plain,
    kind: "u32",
};

pub(crate) fn width(x: AttrType) -> Option<(usize, bool, &'static str)> {
    Some(match x {
        AttrType::U8 => (1, false, "u8"),
        AttrType::U16 => (2, false, "u16"),
        AttrType::U32 => (4, false, "u32"),
        AttrType::U64 => (8, false, "u64"),
        AttrType::S8 => (1, true, "s8"),
        AttrType::S16 => (2, true, "s16"),
        AttrType::S32 => (4, true, "s32"),
        AttrType::S64 => (8, true, "s64"),
        AttrType::Uint => (8, false, "uint"),
        AttrType::Sint => (8, true, "sint"),
        _ => return None,
    })
}

pub(crate) fn member_width(x: MemberType) -> Option<(usize, bool, &'static str)> {
    width(match x {
        MemberType::U8 => AttrType::U8,
        MemberType::U16 => AttrType::U16,
        MemberType::U32 => AttrType::U32,
        MemberType::U64 => AttrType::U64,
        MemberType::S8 => AttrType::S8,
        MemberType::S16 => AttrType::S16,
        MemberType::S32 => AttrType::S32,
        MemberType::S64 => AttrType::S64,
        MemberType::String | MemberType::Binary => return None,
    })
}

pub(crate) const fn order(x: Option<&ByteOrder>) -> Order {
    match x {
        None => Order::Native,
        Some(ByteOrder::BigEndian) => Order::Big,
        Some(ByteOrder::LittleEndian) => Order::Little,
    }
}

pub(crate) fn names<'a, X: Extension + 'a>(
    r: &Resolved<'a, X>,
    name: Option<&String>,
    as_flags: bool,
) -> Names<'a> {
    match name.and_then(|x| r.definition(x)) {
        None => Names::Plain,
        Some(x) => match (x.r#type, as_flags) {
            (DefinitionType::Flags, _) | (DefinitionType::Enum, true) => Names::Flags(x),
            (DefinitionType::Enum, false) => Names::Enum(x),
            (DefinitionType::Const | DefinitionType::Struct, _) => Names::Plain,
        },
    }
}

impl Int<'_> {
    pub(crate) fn decode(&self, xs: &[u8]) -> Option<Node> {
        let value = self.read(xs)?;

        Some(match self.names {
            Names::Plain => Node::Int(value),
            Names::Enum(x) => x
                .values()
                .into_iter()
                .flatten()
                .flatten()
                .find(|(_, v)| i128::from(*v) == value)
                .map_or(Node::Int(value), |(x, _)| Node::key(&x.name)),
            Names::Flags(x) => flags(x, value).unwrap_or(Node::Int(value)),
        })
    }

    fn read(&self, xs: &[u8]) -> Option<i128> {
        if xs.len() != self.width {
            return None;
        }

        let mut wide = [0; 8];

        let ordered: Vec<u8> = match self.order {
            Order::Native if cfg!(target_endian = "big") => xs.iter().rev().copied().collect(),
            Order::Big => xs.iter().rev().copied().collect(),
            Order::Native | Order::Little => xs.to_vec(),
        };

        for (to, from) in wide.iter_mut().zip(ordered) {
            *to = from;
        }

        let unsigned = u64::from_le_bytes(wide);

        let shift = 64 - 8 * self.width;

        Some(match self.signed {
            true => i128::from(i64::from_le_bytes(wide) << shift >> shift),
            false => i128::from(unsigned),
        })
    }

    fn range(&self) -> (i128, i128) {
        let bits = 8 * self.width;

        match self.signed {
            true => (-(1 << (bits - 1)), (1 << (bits - 1)) - 1),
            false => (0, (1 << bits) - 1),
        }
    }

    pub(crate) fn value(&self, x: &Node, at: &At<'_>) -> Result<i128, Error> {
        match (x, self.names) {
            (Node::Int(x), _) => Ok(*x),
            (Node::Str(name), Names::Enum(def)) => def
                .values()
                .into_iter()
                .flatten()
                .flatten()
                .find(|(x, _)| x.name == *name)
                .map(|(_, v)| i128::from(v))
                .ok_or_else(|| unknown_entry(at, def, name)),
            (Node::List(xs), Names::Flags(def)) => xs.iter().try_fold(0, |acc, x| {
                let bit = match x {
                    Node::Int(x) => *x,
                    Node::Str(name) => bits(def)
                        .find(|(x, _)| x == name)
                        .map(|(_, bit)| i128::from(bit))
                        .ok_or_else(|| unknown_entry(at, def, name))?,
                    _ => return Err(at.shape("a flag name or an integer")),
                };

                Ok(acc | bit)
            }),
            (_, Names::Plain) => Err(at.shape("an integer")),
            (_, Names::Enum(_)) => Err(at.shape("an integer or an entry name")),
            (_, Names::Flags(_)) => Err(at.shape("an integer or a list of flag names")),
        }
    }

    pub(crate) fn put(&self, value: i128, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        let (min, max) = self.range();

        if !(min..=max).contains(&value) {
            return Err(Error::OutOfRange {
                at: at.place(),
                value,
                kind: self.kind,
            });
        }

        let le = value.to_le_bytes();
        let xs = le.get(..self.width).unwrap_or_default();

        match self.order {
            Order::Native if cfg!(target_endian = "big") => buf.extend(xs.iter().rev()),
            Order::Big => buf.extend(xs.iter().rev()),
            Order::Native | Order::Little => buf.extend_from_slice(xs),
        }

        Ok(())
    }

    pub(crate) fn encode(&self, x: &Node, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        let value = self.value(x, at)?;

        self.put(value, at, buf)
    }
}

fn unknown_entry(at: &At<'_>, def: &Definition, name: &str) -> Error {
    Error::UnknownEntry {
        at: at.place(),
        definition: def.name.clone(),
        name: name.to_owned(),
    }
}

fn bits(def: &Definition) -> impl Iterator<Item = (&str, u64)> {
    def.values()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|(x, v)| {
            u32::try_from(v)
                .ok()
                .and_then(|v| 1_u64.checked_shl(v))
                .map(|bit| (x.name.as_str(), bit))
        })
}

fn flags(def: &Definition, value: i128) -> Option<Node> {
    let value = u64::try_from(value).ok()?;

    let named: Vec<(&str, u64)> = bits(def).filter(|(_, bit)| value & bit != 0).collect();

    let covered = named.iter().fold(0, |acc, (_, bit)| acc | bit);

    (covered == value).then(|| Node::List(named.iter().map(|(x, _)| Node::key(x)).collect()))
}
