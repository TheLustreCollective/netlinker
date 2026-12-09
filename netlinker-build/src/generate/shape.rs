use crate::{
    Error,
    generate::{
        names::{pascal, snake},
        rules::{Rules, Side},
    },
    resolve::{Attr, Resolved},
    spec::{AttrType, ByteOrder, DefinitionType, Extension},
};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

pub(crate) enum Kind {
    Scalar {
        reader: Ident,
        wire: Ident,
        target: Option<TokenStream>,
    },
    Str(Ending),
    Bytes,
    Flag,
    Nest {
        set: String,
        record: Ident,
    },
}

/// What a string attribute holds at its end: its zero byte, or, with
/// `checks: { unterminated-ok: true }`, its zero byte or nothing.
pub(crate) enum Ending {
    Nul,
    NulOrNothing,
}

pub(crate) struct Field {
    pub(crate) attr: String,
    pub(crate) number: u16,
    pub(crate) ident: Ident,
    pub(crate) kind: Kind,
    pub(crate) multi: bool,
    pub(crate) optional: bool,
    pub(crate) attrs: Vec<TokenStream>,
    pub(crate) def: Option<String>,
}

pub(crate) fn record_name(rules: &Rules, set: &str) -> Result<Ident, Error> {
    rules
        .item(set, false)
        .rename
        .map_or_else(|| pascal(set), Ok)
}

pub(crate) fn unsupported(construct: &'static str, place: String) -> Error {
    Error::Unsupported { construct, place }
}

fn scalar(r#type: AttrType, big: bool) -> Option<(&'static str, &'static str)> {
    Some(match (r#type, big) {
        (AttrType::U8, _) => ("u8", "u8"),
        (AttrType::S8, _) => ("i8", "i8"),
        (AttrType::U16, false) => ("u16", "u16"),
        (AttrType::U16, true) => ("u16_be", "u16"),
        (AttrType::U32, false) => ("u32", "u32"),
        (AttrType::U32, true) => ("u32_be", "u32"),
        (AttrType::U64, false) => ("u64", "u64"),
        (AttrType::U64, true) => ("u64_be", "u64"),
        (AttrType::S16, false) => ("i16", "i16"),
        (AttrType::S16, true) => ("i16_be", "i16"),
        (AttrType::S32, false) => ("i32", "i32"),
        (AttrType::S32, true) => ("i32_be", "i32"),
        (AttrType::S64, false) => ("i64", "i64"),
        (AttrType::S64, true) => ("i64_be", "i64"),
        (AttrType::Uint, false) => ("uint", "u64"),
        (AttrType::Sint, false) => ("sint", "i64"),
        _ => return None,
    })
}

fn ending<X: Extension>(x: &Attr<'_, X>) -> Ending {
    match x
        .property(|x| x.checks.as_ref())
        .and_then(|x| x.unterminated_ok)
    {
        Some(true) => Ending::NulOrNothing,
        Some(false) | None => Ending::Nul,
    }
}

fn wire_kind<X: Extension>(
    rules: &Rules,
    x: &Attr<'_, X>,
    fail: &impl Fn(&'static str) -> Error,
) -> Result<Option<Kind>, Error> {
    let r#type = *x
        .property(|x| x.r#type.as_ref())
        .ok_or_else(|| fail("attribute without a type"))?;

    if x.property(|x| x.r#struct.as_ref()).is_some() {
        return Err(fail("struct binary"));
    }

    let big = match x.property(|x| x.byte_order.as_ref()) {
        None => false,
        Some(ByteOrder::BigEndian) => true,
        Some(ByteOrder::LittleEndian) => return Err(fail("byte-order little-endian")),
    };

    let kind = match r#type {
        AttrType::Pad => return Ok(None),
        AttrType::Unused => return Err(fail("unused attribute in a message")),
        AttrType::Bitfield32 => return Err(fail("bitfield32")),
        AttrType::IndexedArray => return Err(fail("indexed-array")),
        AttrType::NestTypeValue => return Err(fail("nest-type-value")),
        AttrType::Flag => Kind::Flag,
        AttrType::String => Kind::Str(ending(x)),
        AttrType::Binary => Kind::Bytes,
        AttrType::Nest => {
            let set = x
                .property(|x| x.nested_attributes.as_ref())
                .ok_or_else(|| fail("nest without nested-attributes"))?;

            Kind::Nest {
                set: set.clone(),
                record: record_name(rules, set)?,
            }
        }
        AttrType::Uint
        | AttrType::Sint
        | AttrType::U8
        | AttrType::U16
        | AttrType::U32
        | AttrType::U64
        | AttrType::S8
        | AttrType::S16
        | AttrType::S32
        | AttrType::S64 => {
            let (reader, wire) =
                scalar(r#type, big).ok_or_else(|| fail("byte-order on uint or sint"))?;
            Kind::Scalar {
                reader: format_ident!("{reader}"),
                wire: format_ident!("{wire}"),
                target: None,
            }
        }
    };

    Ok(Some(kind))
}

fn configured_type(kind: Kind, (path, ty): (String, syn::Type)) -> Result<Kind, Error> {
    match kind {
        Kind::Scalar { reader, wire, .. } => Ok(Kind::Scalar {
            reader,
            wire,
            target: Some(quote!(#ty)),
        }),
        _ => Err(Error::Setting {
            path,
            problem: "field_type needs an integer attribute",
        }),
    }
}

fn enum_type<X: Extension>(
    family: &Resolved<'_, X>,
    rules: &Rules,
    x: &Attr<'_, X>,
    kind: Kind,
) -> Result<(Kind, Option<String>), Error> {
    let Kind::Scalar { reader, wire, .. } = kind else {
        return Ok((kind, None));
    };

    let flags = x.property(|x| x.enum_as_flags.as_ref()) == Some(&true);

    let (target, def) = match x.property(|x| x.r#enum.as_ref()) {
        Some(name)
            if !flags
                && family.definition(name).map(|x| x.r#type) == Some(DefinitionType::Enum) =>
        {
            let item = rules.item(name, true);

            match item.extern_path {
                Some(path) => (Some(quote!(#path)), None),
                None => {
                    let ident = item.rename.map_or_else(|| pascal(name), Ok)?;

                    (Some(quote!(#ident)), Some(name.clone()))
                }
            }
        }
        _ => (None, None),
    };

    Ok((
        Kind::Scalar {
            reader,
            wire,
            target,
        },
        def,
    ))
}

pub(crate) fn shape<X: Extension>(
    family: &Resolved<'_, X>,
    rules: &Rules,
    op: Option<(&str, Side)>,
    set: &str,
    x: &Attr<'_, X>,
) -> Result<Option<Field>, Error> {
    let name = &x.spec.name;
    let fail = |construct| unsupported(construct, format!("attribute `{set}.{name}`"));

    let Some(kind) = wire_kind(rules, x, &fail)? else {
        return Ok(None);
    };

    let multi = x.property(|x| x.multi_attr.as_ref()) == Some(&true);

    if multi && matches!(kind, Kind::Flag) {
        return Err(fail("multi-attr flag"));
    }

    let settings = rules.field(op, set, name)?;

    let (kind, def) = match settings.ty {
        Some(ty) => (configured_type(kind, ty)?, None),
        None => enum_type(family, rules, x, kind)?,
    };

    if let Some(path) = settings.optional.clone()
        && (multi || matches!(kind, Kind::Flag))
    {
        return Err(Error::Setting {
            path,
            problem: "optional needs an attribute that is not a flag or multi-attr",
        });
    }

    Ok(Some(Field {
        attr: name.clone(),
        number: x.value,
        ident: settings.rename.map_or_else(|| snake(name), Ok)?,
        kind,
        multi,
        optional: settings.optional.is_some(),
        attrs: settings.attrs,
        def,
    }))
}
