use crate::Error;
use core::fmt;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Literal {
    Int(i64),
    Name(String),
}

impl<'de> Deserialize<'de> for Literal {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;

        impl Visitor<'_> for V {
            type Value = Literal;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an integer or a name")
            }

            fn visit_i64<E: de::Error>(self, x: i64) -> Result<Literal, E> {
                Ok(Literal::Int(x))
            }

            fn visit_u64<E: de::Error>(self, x: u64) -> Result<Literal, E> {
                i64::try_from(x)
                    .map(Literal::Int)
                    .map_err(|_| E::custom(format_args!("{x} does not fit in i64")))
            }

            fn visit_str<E: de::Error>(self, x: &str) -> Result<Literal, E> {
                Ok(Literal::Name(x.to_owned()))
            }
        }

        d.deserialize_any(V)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DefinitionType {
    Const,
    Enum,
    Flags,
    Struct,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    Uapi,
    Kernel,
    User,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ByteOrder {
    LittleEndian,
    BigEndian,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayHint {
    Hex,
    Mac,
    Fddi,
    Ipv4,
    Ipv6,
    Ipv4OrV6,
    Uuid,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MemberType {
    U8,
    U16,
    U32,
    U64,
    S8,
    S16,
    S32,
    S64,
    String,
    Binary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub value: Option<i64>,
    pub doc: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryMap {
    name: String,
    value: Option<i64>,
    doc: Option<String>,
}

impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = Entry;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a name or a mapping with a name")
            }

            fn visit_str<E: de::Error>(self, x: &str) -> Result<Entry, E> {
                Ok(Entry {
                    name: x.to_owned(),
                    value: None,
                    doc: None,
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Entry, A::Error> {
                let EntryMap { name, value, doc } =
                    EntryMap::deserialize(de::value::MapAccessDeserializer::new(map))?;

                Ok(Entry { name, value, doc })
            }
        }

        d.deserialize_any(V)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Member {
    pub name: String,
    pub r#type: MemberType,
    pub len: Option<Literal>,
    pub byte_order: Option<ByteOrder>,
    pub doc: Option<String>,
    pub r#enum: Option<String>,
    pub display_hint: Option<DisplayHint>,
    pub r#struct: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Definition {
    pub name: String,
    pub r#type: DefinitionType,
    pub header: Option<String>,
    pub scope: Option<Scope>,
    pub doc: Option<String>,
    pub value: Option<Literal>,
    pub value_start: Option<Literal>,
    pub entries: Option<Vec<Entry>>,
    pub render_max: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub enum_name: Option<Option<String>>,
    pub name_prefix: Option<String>,
    pub enum_cnt_name: Option<String>,
    pub members: Option<Vec<Member>>,
}

pub(crate) fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

impl Definition {
    pub fn values(&self) -> Option<impl Iterator<Item = Result<(&Entry, i64), Error>>> {
        let start = match &self.value_start {
            None => 0,
            Some(Literal::Int(x)) => *x,
            Some(Literal::Name(_)) => return None,
        };

        Some(self.entries.iter().flatten().scan(Some(start), |next, x| {
            let value = x.value.or(*next);

            *next = value.and_then(|x| x.checked_add(1));

            Some(
                value
                    .map(|value| (x, value))
                    .ok_or_else(|| Error::Overflow {
                        place: format!("definition `{}`", self.name),
                        item: "entry",
                        name: x.name.clone(),
                        limit: i64::MAX,
                    }),
            )
        }))
    }
}
