use serde::{
    Deserialize, Deserializer,
    de::{self, Visitor},
    forward_to_deserialize_any,
};
use std::collections::BTreeSet;

#[derive(Debug)]
enum Stop {
    Fields(&'static [&'static str]),
    Other,
}

impl core::fmt::Display for Stop {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Fields(x) => write!(f, "the keys {x:?}"),
            Self::Other => f.write_str("not a struct"),
        }
    }
}

impl std::error::Error for Stop {}

impl de::Error for Stop {
    fn custom<T: core::fmt::Display>(_: T) -> Self {
        Self::Other
    }
}

struct Fields;

impl<'de> Deserializer<'de> for Fields {
    type Error = Stop;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Stop> {
        Err(Stop::Other)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Stop> {
        Err(Stop::Fields(fields))
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map enum identifier ignored_any
    }
}

pub fn keys<'de, T: Deserialize<'de>>() -> Option<BTreeSet<String>> {
    match T::deserialize(Fields) {
        Err(Stop::Fields(x)) => Some(x.iter().map(|x| (*x).to_owned()).collect()),
        Err(Stop::Other) | Ok(_) => None,
    }
}

pub fn setters(source: &str) -> BTreeSet<String> {
    let file = syn::parse_file(source).expect("a Rust file");

    let builder = |x: &syn::ItemImpl| {
        x.trait_.is_none()
            && matches!(&*x.self_ty, syn::Type::Path(x) if x.path.is_ident("Builder"))
    };

    let setter = |x: &syn::ImplItemFn| {
        matches!(x.vis, syn::Visibility::Public(_))
            && x.sig
                .receiver()
                .is_some_and(|x| matches!(x.kind, syn::ReceiverKind::Value))
            && matches!(&x.sig.output, syn::ReturnType::Type(_, x) if matches!(&**x, syn::Type::Path(x) if x.path.is_ident("Self")))
    };

    file.items
        .iter()
        .filter_map(|x| match x {
            syn::Item::Impl(x) if builder(x) => Some(x),
            _ => None,
        })
        .flat_map(|x| &x.items)
        .filter_map(|x| match x {
            syn::ImplItem::Fn(x) if setter(x) => Some(x.sig.ident.to_string().replace('_', "-")),
            _ => None,
        })
        .collect()
}
