use crate::{
    resolve::Resolved,
    spec::{DefinitionType, Extension, Literal, MemberType},
    text::{
        error::{At, Error},
        int::{Int, member_width, names, order},
        node::{Fields, Node},
    },
};

#[derive(Clone)]
enum Member<'a> {
    Int(Int<'a>),
    Str(usize),
    Bytes(usize),
    Struct(Layout<'a>),
}

#[derive(Clone)]
pub(crate) struct Layout<'a> {
    members: Vec<(&'a str, Member<'a>)>,
}

const DEPTH: usize = 16;

fn len<X: Extension>(r: &Resolved<'_, X>, x: Option<&Literal>) -> Option<usize> {
    let value = match x? {
        Literal::Int(x) => *x,
        Literal::Name(x) => match r.definition(x)?.value.as_ref()? {
            Literal::Int(x) => *x,
            Literal::Name(_) => return None,
        },
    };

    usize::try_from(value).ok()
}

pub(crate) fn layout<'a, X: Extension + 'a>(
    r: &Resolved<'a, X>,
    name: &str,
    depth: usize,
) -> Option<Layout<'a>> {
    let x = r
        .definition(name)
        .filter(|x| x.r#type == DefinitionType::Struct)?;

    let members = x
        .members
        .as_deref()?
        .iter()
        .map(|m| {
            let member = match (m.r#type, &m.r#struct) {
                (MemberType::Binary, Some(x)) if depth < DEPTH => {
                    Member::Struct(layout(r, x, depth + 1)?)
                }
                (MemberType::Binary, _) => Member::Bytes(len(r, m.len.as_ref())?),
                (MemberType::String, _) => Member::Str(len(r, m.len.as_ref())?),
                (x, _) => {
                    let (width, signed, kind) = member_width(x)?;

                    Member::Int(Int {
                        width,
                        signed,
                        order: order(m.byte_order.as_ref()),
                        names: names(r, m.r#enum.as_ref(), false),
                        kind,
                    })
                }
            };

            Some((m.name.as_str(), member))
        })
        .collect::<Option<Vec<_>>>()?;

    Some(Layout { members })
}

impl Layout<'_> {
    pub(crate) fn size(&self) -> usize {
        self.members
            .iter()
            .map(|(_, x)| match x {
                Member::Int(x) => x.width,
                Member::Str(len) | Member::Bytes(len) => *len,
                Member::Struct(x) => x.size(),
            })
            .sum()
    }

    pub(crate) fn decode(&self, xs: &[u8]) -> Option<Node> {
        if xs.len() != self.size() {
            return None;
        }

        let mut rest = xs;

        let mut map = vec![];

        for (name, x) in &self.members {
            let size = match x {
                Member::Int(x) => x.width,
                Member::Str(len) | Member::Bytes(len) => *len,
                Member::Struct(x) => x.size(),
            };

            let (part, next) = rest.split_at_checked(size)?;

            let node = match x {
                Member::Int(x) => x.decode(part)?,
                Member::Bytes(_) => Node::hex(part),
                Member::Struct(x) => x.decode(part)?,
                Member::Str(_) => {
                    let end = part.iter().position(|x| *x == 0).unwrap_or(part.len());

                    let (text, zeros) = part.split_at(end);

                    match zeros.iter().all(|x| *x == 0) {
                        true => Node::key(core::str::from_utf8(text).ok()?),
                        false => return None,
                    }
                }
            };

            map.push((Node::key(name), node));

            rest = next;
        }

        Some(Node::Map(map))
    }

    pub(crate) fn encode(&self, x: &Node, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        let mut fields = Fields::new(x, at)?;

        for (name, x) in &self.members {
            let value = fields.take(name).ok_or_else(|| Error::Missing {
                at: at.place(),
                key: (*name).to_owned(),
            })?;

            let at = at.key(name);

            match x {
                Member::Int(x) => x.encode(value, &at, buf)?,
                Member::Struct(x) => x.encode(value, &at, buf)?,
                Member::Bytes(len) => {
                    let xs = value.bytes(&at)?;

                    if xs.len() != *len {
                        return Err(Error::WrongLength {
                            at: at.place(),
                            len: xs.len(),
                            fixed: *len,
                        });
                    }

                    buf.extend(xs);
                }
                Member::Str(len) => {
                    let text = value.str(&at)?;

                    if let Some(position) = text.bytes().position(|x| x == 0) {
                        return Err(Error::Nul {
                            at: at.place(),
                            position,
                        });
                    }

                    if text.len() > *len {
                        return Err(at.too_long(text.len(), *len));
                    }

                    buf.extend_from_slice(text.as_bytes());
                    buf.resize(buf.len() + len - text.len(), 0);
                }
            }
        }

        fields.done(at)
    }
}
