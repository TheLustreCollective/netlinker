use core::fmt::{self, Debug};
use serde::{
    Deserialize, Deserializer,
    de::{
        DeserializeOwned, DeserializeSeed, Error as _, IntoDeserializer as _, MapAccess,
        Unexpected, Visitor,
    },
};

pub trait Extension {
    type AttrSet: DeserializeOwned + Clone + Debug + PartialEq;
    type Attribute: DeserializeOwned + Clone + Debug + PartialEq;
    type Operation: DeserializeOwned + Clone + Debug + PartialEq;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strict;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoProperties {}

impl<'de> Deserialize<'de> for NoProperties {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Empty;

        impl<'de> Visitor<'de> for Empty {
            type Value = NoProperties;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a mapping with no extra property")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<NoProperties, A::Error> {
                match map.next_key::<String>()? {
                    Some(key) => Err(A::Error::invalid_value(
                        Unexpected::Other(&format!("property `{key}`")),
                        &"no extra property in this place",
                    )),
                    None => Ok(NoProperties {}),
                }
            }
        }

        d.deserialize_map(Empty)
    }
}

impl Extension for Strict {
    type AttrSet = NoProperties;
    type Attribute = NoProperties;
    type Operation = NoProperties;
}

pub(crate) struct Filter<'m, A, F> {
    pub(crate) map: &'m mut A,
    pub(crate) accept: F,
}

impl<'de, A, F> MapAccess<'de> for Filter<'_, A, F>
where
    A: MapAccess<'de>,
    F: FnMut(&str, &mut A) -> Result<bool, A::Error>,
{
    type Error = A::Error;

    fn next_key_seed<S: DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, A::Error> {
        while let Some(key) = self.map.next_key::<String>()? {
            if !(self.accept)(&key, self.map)? {
                return seed.deserialize(key.into_deserializer()).map(Some);
            }
        }

        Ok(None)
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, A::Error> {
        self.map.next_value_seed(seed)
    }
}

macro_rules! extensible {
    (
        $(#[$meta:meta])*
        pub struct $name:ident<X: Extension>(X::$ext:ident) {
            $(required $req:ident: $req_ty:ty = $req_key:literal,)*
            $(optional $opt:ident: $opt_ty:ty = $opt_key:literal,)*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name<X: Extension> {
            $(pub $req: $req_ty,)*
            $(pub $opt: Option<$opt_ty>,)*
            pub ext: X::$ext,
        }

        impl<'de, X: Extension> serde::Deserialize<'de> for $name<X> {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Visitor<X>(core::marker::PhantomData<X>);

                impl<'de, X: Extension> serde::de::Visitor<'de> for Visitor<X> {
                    type Value = $name<X>;

                    fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                        f.write_str(concat!("a mapping for ", stringify!($name)))
                    }

                    fn visit_map<A: serde::de::MapAccess<'de>>(
                        self,
                        mut map: A,
                    ) -> Result<Self::Value, A::Error> {
                        $(let mut $req: Option<$req_ty> = None;)*
                        $(let mut $opt: Option<$opt_ty> = None;)*

                        let ext = <X::$ext as serde::Deserialize>::deserialize(
                            serde::de::value::MapAccessDeserializer::new(
                                crate::spec::extension::Filter {
                                    map: &mut map,
                                    accept: |key: &str, map: &mut A| {
                                        let duplicate = match key {
                                            $($req_key => $req.replace(map.next_value()?).is_some(),)*
                                            $($opt_key => $opt.replace(map.next_value()?).is_some(),)*
                                            _ => return Ok(false),
                                        };

                                        match duplicate {
                                            true => Err(serde::de::Error::custom(
                                                format_args!("duplicate field `{key}`"),
                                            )),
                                            false => Ok(true),
                                        }
                                    },
                                },
                            ),
                        )?;

                        Ok($name {
                            $($req: $req.ok_or_else(|| serde::de::Error::missing_field($req_key))?,)*
                            $($opt,)*
                            ext,
                        })
                    }
                }

                d.deserialize_map(Visitor(core::marker::PhantomData))
            }
        }
    };
}

// slopguard-disable-next-line unresolved-import -- a macro_rules! macro, not a crate
pub(crate) use extensible;
