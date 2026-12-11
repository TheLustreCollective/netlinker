use crate::text::error::{At, Error};
use core::fmt;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Null,
    Bool(bool),
    Int(i128),
    Str(String),
    List(Vec<Self>),
    Map(Vec<(Self, Self)>),
}

impl Node {
    pub(crate) fn key(name: &str) -> Self {
        Self::Str(name.to_owned())
    }

    pub(crate) fn hex(xs: &[u8]) -> Self {
        Self::Str(xs.iter().map(|x| format!("{x:02x}")).collect())
    }

    pub(crate) fn bytes(&self, at: &At<'_>) -> Result<Vec<u8>, Error> {
        let text = self.str(at)?;

        let digit = |x: u8| {
            char::from(x)
                .to_digit(16)
                .and_then(|x| u8::try_from(x).ok())
        };

        let bad = || Error::Hex {
            at: at.place(),
            text: text.to_owned(),
        };

        text.as_bytes()
            .chunks(2)
            .map(|x| match x {
                [h, l] => digit(*h).zip(digit(*l)).map(|(h, l)| h << 4 | l),
                _ => None,
            })
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(bad)
    }

    pub(crate) fn str(&self, at: &At<'_>) -> Result<&str, Error> {
        match self {
            Self::Str(x) => Ok(x),
            _ => Err(at.shape("a string")),
        }
    }

    fn int(&self, at: &At<'_>) -> Result<i128, Error> {
        match self {
            Self::Int(x) => Ok(*x),
            _ => Err(at.shape("an integer")),
        }
    }

    pub(crate) fn list(&self, at: &At<'_>) -> Result<&[Self], Error> {
        match self {
            Self::List(x) => Ok(x),
            _ => Err(at.shape("a list")),
        }
    }

    pub(crate) fn map(&self, at: &At<'_>) -> Result<&[(Self, Self)], Error> {
        match self {
            Self::Map(x) => Ok(x),
            _ => Err(at.shape("a mapping")),
        }
    }

    pub(crate) fn one(&self, at: &At<'_>) -> Result<(&Self, &Self), Error> {
        match self.map(at)? {
            [(k, v)] => Ok((k, v)),
            _ => Err(at.shape("a mapping with one key")),
        }
    }

    pub(crate) fn number<T: TryFrom<i128>>(
        &self,
        at: &At<'_>,
        kind: &'static str,
    ) -> Result<T, Error> {
        let x = self.int(at)?;

        T::try_from(x).map_err(|_| Error::OutOfRange {
            at: at.place(),
            value: x,
            kind,
        })
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = Node;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a mapping, a list, a string, an integer or a boolean")
            }

            fn visit_unit<E: de::Error>(self) -> Result<Node, E> {
                Ok(Node::Null)
            }

            fn visit_none<E: de::Error>(self) -> Result<Node, E> {
                Ok(Node::Null)
            }

            fn visit_bool<E: de::Error>(self, x: bool) -> Result<Node, E> {
                Ok(Node::Bool(x))
            }

            fn visit_i64<E: de::Error>(self, x: i64) -> Result<Node, E> {
                Ok(Node::Int(x.into()))
            }

            fn visit_u64<E: de::Error>(self, x: u64) -> Result<Node, E> {
                Ok(Node::Int(x.into()))
            }

            fn visit_i128<E: de::Error>(self, x: i128) -> Result<Node, E> {
                Ok(Node::Int(x))
            }

            fn visit_u128<E: de::Error>(self, x: u128) -> Result<Node, E> {
                i128::try_from(x)
                    .map(Node::Int)
                    .map_err(|_| E::custom(format_args!("{x} is too large")))
            }

            fn visit_str<E: de::Error>(self, x: &str) -> Result<Node, E> {
                Ok(Node::Str(x.to_owned()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut xs: A) -> Result<Node, A::Error> {
                let mut list = vec![];

                while let Some(x) = xs.next_element()? {
                    list.push(x);
                }

                Ok(Node::List(list))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut xs: A) -> Result<Node, A::Error> {
                let mut map = vec![];

                while let Some(x) = xs.next_entry()? {
                    map.push(x);
                }

                Ok(Node::Map(map))
            }
        }

        d.deserialize_any(V)
    }
}

/// The keys of a mapping, each taken once; a key that nothing takes is an error.
pub(crate) struct Fields<'n> {
    map: &'n [(Node, Node)],
    taken: Vec<bool>,
}

impl<'n> Fields<'n> {
    pub(crate) fn new(node: &'n Node, at: &At<'_>) -> Result<Self, Error> {
        let map = node.map(at)?;

        Ok(Self {
            map,
            taken: vec![false; map.len()],
        })
    }

    pub(crate) fn take(&mut self, key: &str) -> Option<&'n Node> {
        let i = self
            .map
            .iter()
            .position(|(k, _)| matches!(k, Node::Str(k) if k == key))?;

        if let Some(x) = self.taken.get_mut(i) {
            *x = true;
        }

        self.map.get(i).map(|(_, v)| v)
    }

    pub(crate) fn need(&mut self, key: &'static str, at: &At<'_>) -> Result<&'n Node, Error> {
        self.take(key).ok_or_else(|| Error::Missing {
            at: at.place(),
            key: key.to_owned(),
        })
    }

    pub(crate) fn done(self, at: &At<'_>) -> Result<(), Error> {
        match self.map.iter().zip(self.taken).find(|(_, taken)| !taken) {
            Some(((k, _), _)) => Err(Error::Unexpected {
                at: at.place(),
                key: k.to_string(),
            }),
            None => Ok(()),
        }
    }
}
