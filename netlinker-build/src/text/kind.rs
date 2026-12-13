use crate::{
    resolve::{Attr, Resolved, Set},
    spec::{AttrType, Extension},
    text::{
        DEPTH,
        attrs::{Index, Keys, Named, list},
        error::{At, Error},
        int::{Int, Order, U32, names, order, width},
        layout::{Layout, layout},
        node::{Fields, Node},
    },
};

pub(crate) enum Kind<'a, X: Extension + 'a> {
    Int(Int<'a>),
    Var(Int<'a>),
    Flag,
    Str,
    Bytes,
    Pad,
    Bitfield,
    Struct(Layout<'a>),
    Nest(&'a Resolved<'a, X>, &'a Set<'a, X>),
    Indexed(Box<Self>),
}

impl<'a, X: Extension + 'a> Clone for Kind<'a, X> {
    fn clone(&self) -> Self {
        match self {
            Self::Int(x) => Self::Int(*x),
            Self::Var(x) => Self::Var(*x),
            Self::Flag => Self::Flag,
            Self::Str => Self::Str,
            Self::Bytes => Self::Bytes,
            Self::Pad => Self::Pad,
            Self::Bitfield => Self::Bitfield,
            Self::Struct(x) => Self::Struct(x.clone()),
            Self::Nest(r, set) => Self::Nest(r, set),
            Self::Indexed(x) => Self::Indexed(x.clone()),
        }
    }
}

impl<'a, X: Extension + 'a> Kind<'a, X> {
    pub(crate) fn of(r: &'a Resolved<'a, X>, x: &Attr<'a, X>) -> Option<Self> {
        let r#type = *x.property(|x| x.r#type.as_ref())?;

        Self::typed(r, x, r#type)
    }

    fn typed(r: &'a Resolved<'a, X>, x: &Attr<'a, X>, r#type: AttrType) -> Option<Self> {
        let nested = || {
            x.property(|x| x.nested_attributes.as_ref())
                .and_then(|x| r.set(x))
        };

        let int = |(width, signed, kind)| Int {
            width,
            signed,
            order: order(x.property(|x| x.byte_order.as_ref())),
            names: names(
                r,
                x.property(|x| x.r#enum.as_ref()),
                x.property(|x| x.enum_as_flags.as_ref())
                    .copied()
                    .unwrap_or(false),
            ),
            kind,
        };

        Some(match r#type {
            AttrType::Unused => return None,
            AttrType::Pad => Self::Pad,
            AttrType::Flag => Self::Flag,
            AttrType::String => Self::Str,
            AttrType::Bitfield32 => Self::Bitfield,
            AttrType::Binary => match x.property(|x| x.r#struct.as_ref()) {
                Some(name) => Self::Struct(layout(r, name, 0)?),
                None => Self::Bytes,
            },
            AttrType::Nest => Self::Nest(r, nested()?),
            AttrType::NestTypeValue => {
                let levels = x
                    .property(|x| x.type_value.as_ref())
                    .map_or(1, |x| x.len().max(1));

                (0..levels).fold(Self::Nest(r, nested()?), |x, _| Self::Indexed(Box::new(x)))
            }
            AttrType::IndexedArray => {
                let sub = *x.property(|x| x.sub_type.as_ref())?;

                Self::Indexed(Box::new(Self::typed(r, x, sub)?))
            }
            AttrType::Uint | AttrType::Sint => match int(width(r#type)?) {
                Int {
                    order: Order::Native,
                    ..
                } => Self::Var(int(width(r#type)?)),
                _ => return None,
            },
            x => Self::Int(int(width(x)?)),
        })
    }

    pub(crate) const fn nests(&self) -> bool {
        matches!(self, Self::Nest(..) | Self::Indexed(..))
    }

    pub(crate) fn decode(&self, xs: &[u8], depth: usize) -> Option<Node> {
        match self {
            Self::Int(x) => x.decode(xs),
            Self::Var(x) => match xs.len() {
                4 => Int { width: 4, ..*x }.decode(xs),
                8 => x.decode(xs),
                _ => None,
            },
            Self::Flag => xs.is_empty().then_some(Node::Bool(true)),
            Self::Str => {
                let (0, text) = xs.split_last()? else {
                    return None;
                };

                (!text.contains(&0))
                    .then(|| core::str::from_utf8(text).ok().map(Node::key))
                    .flatten()
            }
            Self::Bytes => Some(Node::hex(xs)),
            Self::Pad => xs
                .iter()
                .all(|x| *x == 0)
                .then(|| Node::Int(xs.len().try_into().unwrap_or_default())),
            Self::Bitfield => {
                let (value, selector) = xs.split_at_checked(4)?;

                Some(Node::Map(vec![
                    (Node::key("value"), U32.decode(value)?),
                    (Node::key("selector"), U32.decode(selector)?),
                ]))
            }
            Self::Struct(x) => x.decode(xs),
            Self::Nest(..) | Self::Indexed(..) if depth >= DEPTH => None,
            Self::Nest(r, set) => Some(list(&Named::new(r, set), xs, depth + 1)),
            Self::Indexed(x) => Some(list(&Index(x), xs, depth + 1)),
        }
    }

    pub(crate) fn encode(&self, x: &Node, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Self::Int(int) => int.encode(x, at, buf),
            Self::Var(int) => {
                let value = int.value(x, at)?;

                let fits = match int.signed {
                    true => i32::try_from(value).is_ok(),
                    false => u32::try_from(value).is_ok(),
                };

                let width = if fits { 4 } else { 8 };

                Int { width, ..*int }.put(value, at, buf)
            }
            Self::Flag => match x {
                Node::Bool(true) => Ok(()),
                _ => Err(at.shape("true")),
            },
            Self::Str => {
                let text = x.str(at)?;

                if let Some(position) = text.bytes().position(|x| x == 0) {
                    return Err(Error::Nul {
                        at: at.place(),
                        position,
                    });
                }

                buf.extend_from_slice(text.as_bytes());
                buf.push(0);

                Ok(())
            }
            Self::Bytes => {
                buf.extend(x.bytes(at)?);

                Ok(())
            }
            Self::Pad => {
                let len = x.number::<u16>(at, "a pad length")?;

                buf.resize(buf.len() + usize::from(len), 0);

                Ok(())
            }
            Self::Bitfield => {
                let mut x = Fields::new(x, at)?;

                U32.encode(x.need("value", at)?, &at.key("value"), buf)?;
                U32.encode(x.need("selector", at)?, &at.key("selector"), buf)?;

                x.done(at)
            }
            Self::Struct(layout) => layout.encode(x, at, buf),
            Self::Nest(r, set) => Named::new(r, set).encode_list(x, at, buf),
            Self::Indexed(kind) => Index(kind).encode_list(x, at, buf),
        }
    }
}
