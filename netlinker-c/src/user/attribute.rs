use crate::{
    Error,
    family::{Family, first_present, lower, unsupported},
    place::Place,
    policy::{Rule, Side, entry, nla::Nla},
    text::{Ident, unique},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::Strict,
};

pub(super) enum Type {
    Value(&'static str),
    Pointer(&'static str),
    Request(Ident),
}

impl Type {
    pub(super) fn declare(&self, name: impl FormatInto<C>) -> c::Tokens {
        match self {
            Self::Value(x) => quote!($(*x) $name),
            Self::Pointer(x) => quote!($(*x) *$name),
            Self::Request(x) => quote!(const struct $x *$name),
        }
    }

    pub(super) fn out(&self) -> c::Tokens {
        match self {
            Self::Value(x) => quote!($(*x) *out),
            Self::Pointer(x) => quote!($(*x) **out),
            Self::Request(x) => quote!(const struct $x **out),
        }
    }

    pub(super) fn items(&self) -> c::Tokens {
        match self {
            Self::Value(x) => quote!(const $(*x) *items),
            Self::Pointer(x) => quote!($(*x) *const *items),
            Self::Request(x) => quote!(const struct $x *items),
        }
    }
}

impl Nla {
    pub(super) const fn reply(self) -> Option<Type> {
        match self {
            Self::U8 => Some(Type::Value("uint8_t")),
            Self::U16 => Some(Type::Value("uint16_t")),
            Self::U32 | Self::Be32 => Some(Type::Value("uint32_t")),
            Self::U64 => Some(Type::Value("uint64_t")),
            Self::S8 => Some(Type::Value("int8_t")),
            Self::S16 => Some(Type::Value("int16_t")),
            Self::S32 => Some(Type::Value("int32_t")),
            Self::S64 => Some(Type::Value("int64_t")),
            Self::Be16 => Some(Type::Value("uint16_t")),
            Self::Uint => Some(Type::Value("uint64_t")),
            Self::Sint => Some(Type::Value("int64_t")),
            Self::Flag => None,
            Self::NulString => Some(Type::Pointer("const char")),
            Self::Binary => Some(Type::Value("struct netlinker_binary")),
            Self::Nested => Some(Type::Pointer("const struct nlattr")),
        }
    }

    fn read(self, pointer: &c::Tokens, value: &c::Tokens) -> c::Tokens {
        match self {
            Self::U8
            | Self::U16
            | Self::U32
            | Self::U64
            | Self::S8
            | Self::S16
            | Self::S32
            | Self::S64 => {
                quote!(netlinker_fixed(a, $pointer, sizeof($value)))
            }
            Self::Be16 => quote!(netlinker_be16(a, $pointer)),
            Self::Be32 => quote!(netlinker_be32(a, $pointer)),
            Self::Uint => quote!(netlinker_uint(a, $pointer)),
            Self::Sint => quote!(netlinker_sint(a, $pointer)),
            Self::Flag => quote!(netlinker_flag(a)),
            Self::NulString => quote!(netlinker_string(a, $pointer)),
            Self::Binary => quote!(netlinker_binary(a, $pointer)),
            Self::Nested => quote!(netlinker_nested(a, $pointer)),
        }
    }
}

pub(super) struct Attribute {
    pub(super) field: Ident,
    pub(super) constant: Ident,
    pub(super) multi: bool,
    pub(super) nested: Option<String>,
    rule: Rule,
}

pub(super) enum Slot {
    Attribute(Box<Attribute>),
    Filler(Ident),
}

fn within(
    signed: bool,
    value: &c::Tokens,
    min: impl FormatInto<C>,
    max: impl FormatInto<C>,
) -> c::Tokens {
    match signed {
        true => quote!(netlinker_within($value, $min, $max)),
        false => quote!(netlinker_uwithin($value, $min, $max)),
    }
}

impl Attribute {
    pub(super) const fn nla(&self) -> Nla {
        self.rule.nla()
    }

    fn check(&self, value: &c::Tokens) -> Option<c::Tokens> {
        let length = quote!($value.len);
        let signed = self.nla().signed();

        let (low, high) = match signed {
            true => ("INT64_MIN", "INT64_MAX"),
            false => ("0", "UINT64_MAX"),
        };

        Some(match &self.rule {
            Rule::Plain(_) | Rule::Nested(_) => return None,
            Rule::Len(Nla::NulString, max) => {
                quote!(netlinker_uwithin(strlen($value), 0, $(max.user())))
            }
            Rule::Len(_, max) => quote!(netlinker_uwithin($length, 0, $(max.user()))),
            Rule::Mask(_, mask) => quote!(netlinker_masked($value, $(format!("{mask:#x}")))),
            Rule::Min(_, min) => within(signed, value, min.user(), high),
            Rule::Max(_, max) => within(signed, value, low, max.user()),
            Rule::Range(Nla::Binary, min, max) => {
                quote!(netlinker_uwithin($length, $(min.user()), $(max.user())))
            }
            Rule::Range(_, min, max) => within(signed, value, min.user(), max.user()),
            Rule::Full(record) => {
                let [min, max] = record.user();

                within(signed, value, min, max)
            }
            Rule::MinLen(min) => quote!(netlinker_uwithin($length, $(min.user()), UINT64_MAX)),
            Rule::ExactLen(len) => {
                let len = len.user();

                quote!(netlinker_uwithin($length, $(&len), $(&len)))
            }
        })
    }

    pub(super) fn bad(&self, pointer: &c::Tokens, value: &c::Tokens) -> c::Tokens {
        let read = self.nla().read(pointer, value);

        quote!($read < 0$(if let Some(x) = self.check(value) => $[' ']|| !$x))
    }

    pub(super) fn slot(
        x: &Family<'_>,
        set: &Set<'_, Strict>,
        a: &Attr<'_, Strict>,
        side: Side,
    ) -> Result<Slot, Error> {
        let place = || Place::Attribute(set.spec.name.clone(), a.spec.name.clone());
        let constant = x.prefix(set.spec).name(place(), &a.spec.name)?;

        let Some(rule) = entry(x, set, a, side)? else {
            return Ok(Slot::Filler(constant));
        };

        let multi = a.property(|x| x.multi_attr.as_ref()) == Some(&true);

        first_present(
            &[
                (
                    "`sub-type` in the user header",
                    a.property(|x| x.sub_type.as_ref()).is_some(),
                ),
                (
                    "a `multi-attr` flag in the user header",
                    multi && matches!(rule.nla(), Nla::Flag),
                ),
            ],
            |construct| unsupported(place(), construct),
        )?;

        Ok(Slot::Attribute(Box::new(Self {
            field: Ident::new(place(), lower(&a.spec.name))?,
            constant,
            multi,
            nested: a
                .property(|x| x.nested_attributes.as_ref())
                .map(|x| lower(x)),
            rule,
        })))
    }
}

const PRESENT: &str = "present";

pub(super) fn presence<'a>(
    set: &str,
    attributes: impl Iterator<Item = &'a Attribute> + Clone,
) -> Result<c::Tokens, Error> {
    unique(
        [Ident::new(
            Place::Presence(set.to_owned()),
            PRESENT.to_owned(),
        )?]
        .into_iter()
        .chain(attributes.clone().map(|a| a.field.clone())),
    )?;

    Ok(quote! {
        struct {
            $(for a in attributes join ($['\r']) => unsigned int $(&a.field) : 1;)
        } $PRESENT;
    })
}

impl Attribute {
    pub(super) fn present(&self, owner: &str) -> c::Tokens {
        quote!($owner->$PRESENT.$(&self.field))
    }
}
