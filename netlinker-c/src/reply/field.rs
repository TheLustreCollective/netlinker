mod values;

use crate::{
    Error,
    family::{Family, lower, unsupported},
    place::Place,
    policy::{Side, entry, nla::Nla},
    reply::{
        setting::{Mark, Walk},
        stem,
    },
    text::Ident,
    uapi,
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, DefinitionType, Strict},
};
pub(super) use values::ByValue;

#[derive(Clone, Copy)]
enum Width {
    U8,
    U16,
    U32,
    S8,
    S16,
    S32,
    Be16,
    Be32,
}

impl Width {
    const fn kernel(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::U16 | Self::Be16 => "u16",
            Self::U32 | Self::Be32 => "u32",
            Self::S8 => "s8",
            Self::S16 => "s16",
            Self::S32 => "s32",
        }
    }

    const fn put(self) -> &'static str {
        match self {
            Self::U8 | Self::S8 => "nla_put_u8",
            Self::U16 | Self::S16 => "nla_put_u16",
            Self::U32 | Self::S32 => "nla_put_u32",
            Self::Be16 => "nla_put_be16",
            Self::Be32 => "nla_put_be32",
        }
    }

    const fn wire(self) -> &'static str {
        match self {
            Self::U8 | Self::S8 => "u8",
            Self::U16 | Self::S16 | Self::Be16 => "u16",
            Self::U32 | Self::S32 | Self::Be32 => "u32",
        }
    }

    const fn signed(self) -> bool {
        matches!(self, Self::S8 | Self::S16 | Self::S32)
    }
}

enum Value {
    Fixed {
        width: Width,
        named: Option<Ident>,
    },
    Wide {
        signed: bool,
        named: Option<Ident>,
        pad: Ident,
    },
    Var {
        signed: bool,
    },
    Flag,
    String,
    Binary(Ident),
    Nest {
        record: Ident,
        nest: Ident,
    },
}

pub(super) enum Type {
    Plain(c::Tokens),
    Pointer(c::Tokens),
}

impl Type {
    pub(super) fn declare(&self, name: impl FormatInto<C>) -> c::Tokens {
        match self {
            Self::Plain(x) => quote!($x $name),
            Self::Pointer(x) => quote!($x *$name),
        }
    }

    fn constant(&self, name: impl FormatInto<C>) -> c::Tokens {
        match self {
            Self::Plain(x) => quote!(const $x *$name),
            Self::Pointer(x) => quote!($x *const *$name),
        }
    }
}

fn wide(signed: bool) -> &'static str {
    match signed {
        true => "s64",
        false => "u64",
    }
}

impl Value {
    fn scalar(named: Option<&Ident>, plain: &'static str) -> c::Tokens {
        match named {
            Some(x) => quote!(enum $x),
            None => quote!($plain),
        }
    }

    fn member(&self) -> Type {
        match self {
            Self::Fixed { width, named } => {
                Type::Plain(Self::scalar(named.as_ref(), width.kernel()))
            }
            Self::Wide { signed, named, .. } => {
                Type::Plain(Self::scalar(named.as_ref(), wide(*signed)))
            }
            Self::Var { signed } => Type::Plain(quote!($(wide(*signed)))),
            Self::Flag => Type::Plain(quote!(bool)),
            Self::String => Type::Pointer(quote!(const char)),
            Self::Binary(x) => Type::Plain(quote!(struct $x)),
            Self::Nest { record, .. } => Type::Pointer(quote!(const struct $record)),
        }
    }

    fn item(&self) -> Type {
        match self {
            Self::Nest { record, .. } => Type::Plain(quote!(struct $record)),
            _ => self.member(),
        }
    }

    fn put(&self, constant: &Ident, v: &c::Tokens) -> c::Tokens {
        match self {
            Self::Fixed { width, named } => {
                let wire = width.wire();

                let v = match (width, named.is_some() || width.signed()) {
                    (Width::Be16, _) => quote!(cpu_to_be16($v)),
                    (Width::Be32, _) => quote!(cpu_to_be32($v)),
                    (_, true) => quote!(($wire)$v),
                    (_, false) => v.clone(),
                };

                quote!($(width.put())(msg, $constant, $v))
            }
            Self::Wide { signed, named, pad } => {
                let v = match *signed || named.is_some() {
                    true => quote!((u64)$v),
                    false => v.clone(),
                };

                quote!(nla_put_u64_64bit(msg, $constant, $v, $pad))
            }
            Self::Var { signed: false } => quote! {
                $v == (u32)$v ? nla_put_u32(msg, $constant, (u32)$v) : nla_put(msg, $constant, sizeof($v), &$v)
            },
            Self::Var { signed: true } => quote! {
                $v == (s32)$v ? nla_put_u32(msg, $constant, (u32)(s32)$v) : nla_put(msg, $constant, sizeof($v), &$v)
            },
            Self::Flag => quote!($v ? nla_put_flag(msg, $constant) : 0),
            Self::String => quote!(nla_put_string(msg, $constant, $v)),
            Self::Binary(_) => quote!(nla_put(msg, $constant, $v.len, $v.data)),
            Self::Nest { nest, .. } => quote!($nest(msg, $constant, $v)),
        }
    }

    fn test(&self, v: &c::Tokens) -> Option<c::Tokens> {
        match self {
            Self::String | Self::Nest { .. } => Some(v.clone()),
            Self::Binary(_) => Some(quote!($v.data)),
            Self::Fixed { .. } | Self::Wide { .. } | Self::Var { .. } | Self::Flag => None,
        }
    }

    fn pointed(&self) -> c::Tokens {
        match self {
            Self::Nest { .. } => quote!(item),
            Self::Binary(_) => quote!((*item)),
            Self::Fixed { .. }
            | Self::Wide { .. }
            | Self::Var { .. }
            | Self::Flag
            | Self::String => quote!(*item),
        }
    }

    const fn pointer(&self) -> bool {
        matches!(self, Self::String | Self::Binary(_) | Self::Nest { .. })
    }

    pub(super) const fn binary(&self) -> Option<&Ident> {
        match self {
            Self::Binary(x) => Some(x),
            _ => None,
        }
    }
}

enum Flow {
    Pull,
    Push(Ident),
    Values(Ident),
}

enum Form {
    Required,
    Optional,
    List(Flow),
}

pub(super) struct Field {
    pub(super) name: Ident,
    constant: Ident,
    value: Value,
    form: Form,
}

fn named(x: &Family<'_>, a: &Attr<'_, Strict>) -> Result<Option<Ident>, Error> {
    let flags = a.property(|x| x.enum_as_flags.as_ref()) == Some(&true);

    let Some(d) = a
        .property(|x| x.r#enum.as_ref())
        .and_then(|name| x.resolved.definition(name))
        .filter(|d| d.r#type == DefinitionType::Enum && !flags && uapi::foreign(d).is_none())
    else {
        return Ok(None);
    };

    Ident::new(
        Place::Definition(d.name.clone()),
        lower(&format!("{}-{}", x.spec().name, d.name)),
    )
    .map(Some)
}

fn pad(x: &Family<'_>, set: &Set<'_, Strict>, place: &Place) -> Result<Ident, Error> {
    let a = set
        .attributes()
        .find(|a| a.property(|x| x.r#type.as_ref()) == Some(&AttrType::Pad))
        .ok_or_else(|| Error::Pad {
            place: place.to_string(),
        })?;

    x.prefix(set.spec).name(
        Place::Attribute(set.spec.name.clone(), a.spec.name.clone()),
        &a.spec.name,
    )
}

fn value(
    x: &Family<'_>,
    set: &Set<'_, Strict>,
    a: &Attr<'_, Strict>,
    nla: Nla,
) -> Result<Value, Error> {
    let place = || Place::Attribute(set.spec.name.clone(), a.spec.name.clone());

    let fixed = |width| {
        Ok::<_, Error>(Value::Fixed {
            width,
            named: named(x, a)?,
        })
    };

    let wide = |signed| {
        Ok::<_, Error>(Value::Wide {
            signed,
            named: named(x, a)?,
            pad: pad(x, set, &place())?,
        })
    };

    match nla {
        Nla::U8 => fixed(Width::U8),
        Nla::U16 => fixed(Width::U16),
        Nla::U32 => fixed(Width::U32),
        Nla::S8 => fixed(Width::S8),
        Nla::S16 => fixed(Width::S16),
        Nla::S32 => fixed(Width::S32),
        Nla::Be16 => fixed(Width::Be16),
        Nla::Be32 => fixed(Width::Be32),
        Nla::U64 => wide(false),
        Nla::S64 => wide(true),
        Nla::Uint => Ok(Value::Var { signed: false }),
        Nla::Sint => Ok(Value::Var { signed: true }),
        Nla::Flag => Ok(Value::Flag),
        Nla::NulString => Ok(Value::String),
        Nla::Binary => Ok(Value::Binary(Ident::new(
            place(),
            format!("{}_nl_binary", lower(&x.spec().name)),
        )?)),
        Nla::Nested => {
            let nested = a
                .property(|x| x.nested_attributes.as_ref())
                .ok_or_else(|| {
                    unsupported(
                        place(),
                        "a nest with no `nested-attributes` in the reply header",
                    )
                })?;

            let record = Ident::new(place(), stem(x, nested))?;

            Ok(Value::Nest {
                nest: record.between("", "_nest"),
                record,
            })
        }
    }
}

impl Field {
    pub(super) fn new(
        x: &Family<'_>,
        (set, a): (&Set<'_, Strict>, &Attr<'_, Strict>),
        mark: Mark,
        record: &Ident,
    ) -> Result<Option<Self>, Error> {
        let place = || Place::Attribute(set.spec.name.clone(), a.spec.name.clone());

        let Some(rule) = entry(x, set, a, Side::Reply)? else {
            return Ok(None);
        };

        let multi = a.property(|x| x.multi_attr.as_ref()) == Some(&true);

        if multi && matches!(rule.nla(), Nla::Flag) {
            return Err(unsupported(
                place(),
                "a `multi-attr` flag in the reply header",
            ));
        }

        let name = Ident::new(place(), lower(&a.spec.name))?;

        let form = match (multi, mark) {
            (true, Mark::Walked(Walk::Push)) => {
                Form::List(Flow::Push(name.between(&format!("{record}_"), "_push")))
            }
            (true, Mark::Walked(Walk::Values)) => {
                Form::List(Flow::Values(name.between(&format!("{record}_"), "_each")))
            }
            (true, Mark::Plain | Mark::Optional) => Form::List(Flow::Pull),
            (false, Mark::Optional) => Form::Optional,
            (false, Mark::Plain | Mark::Walked(_)) => Form::Required,
        };

        Ok(Some(Self {
            name,
            constant: x.prefix(set.spec).name(place(), &a.spec.name)?,
            value: value(x, set, a, rule.nla())?,
            form,
        }))
    }

    pub(super) fn binary(&self) -> Option<&Ident> {
        self.value.binary()
    }

    pub(super) const fn optional(&self) -> bool {
        matches!(self.form, Form::Optional)
    }

    pub(super) const fn walker(&self) -> Option<&Ident> {
        match &self.form {
            Form::List(Flow::Push(x) | Flow::Values(x)) => Some(x),
            Form::List(Flow::Pull) | Form::Required | Form::Optional => None,
        }
    }

    pub(super) const fn nests(&self) -> Option<&Ident> {
        match (&self.form, &self.value) {
            (Form::List(Flow::Values(_)), _) => None,
            (_, Value::Nest { record, .. }) => Some(record),
            (_, _) => None,
        }
    }

    pub(super) fn present(&self) -> bool {
        self.optional() && !self.value.pointer()
    }

    pub(super) fn declare(&self) -> c::Tokens {
        let name = &self.name;

        match self.form {
            Form::List(Flow::Pull) => {
                let out = self.value.item().declare(quote!(*out));

                quote! {
                    struct {
                        int (*next)(void *ctx, $out);
                        void *ctx;
                    } $name;
                }
            }
            Form::List(Flow::Push(_)) => {
                let item = self.value.item().constant(quote!(item));

                quote! {
                    struct {
                        int (*each)(void *ctx, int (*put)(void *to, $item), void *to);
                        void *ctx;
                    } $name;
                }
            }
            Form::List(Flow::Values(_)) => quote! {
                struct {
                    void *ctx;
                } $name;
            },
            Form::Required | Form::Optional => quote!($(self.value.member().declare(name));),
        }
    }

    pub(super) fn required(&self, v: &c::Tokens) -> c::Tokens {
        let put = self.value.put(&self.constant, v);

        match self.value.test(v) {
            Some(test) => quote!($test ? $put : -EINVAL),
            None => put,
        }
    }

    fn expression(&self) -> c::Tokens {
        let v = quote!(x->$(&self.name));
        let put = self.value.put(&self.constant, &v);

        match (self.optional(), self.value.test(&v)) {
            (true, Some(test)) => quote!($test ? $put : 0),
            (true, None) => quote!(x->present.$(&self.name) ? $put : 0),
            (false, _) => self.required(&v),
        }
    }

    pub(super) fn before(&self) -> Option<c::Tokens> {
        match &self.form {
            Form::List(Flow::Push(pusher)) => Some(self.pusher(pusher)),
            Form::List(Flow::Values(each)) => Some(quote! {
                static __always_inline int $each(void *ctx, struct sk_buff *msg, int type);
            }),
            Form::List(Flow::Pull) | Form::Required | Form::Optional => None,
        }
    }

    fn pusher(&self, pusher: &Ident) -> c::Tokens {
        let v = self.value.pointed();

        let put = match self.value {
            Value::Nest { .. } => self.value.put(&self.constant, &v),
            _ => self.required(&v),
        };

        quote! {
            static inline int $pusher(void *to, $(self.value.item().constant(quote!(item))))
            {
                struct sk_buff *msg = to;

                return $put;
            }
        }
    }

    fn pulled(&self) -> c::Tokens {
        let name = &self.name;

        let item = quote!(item);

        let v = match self.value {
            Value::Nest { .. } => quote!(&item),
            _ => item.clone(),
        };

        let put = match self.value {
            Value::Nest { .. } => self.value.put(&self.constant, &v),
            _ => self.required(&v),
        };

        quote! {
            if (!x->$name.next)
                return -EINVAL;

            for (;;) {
                $(self.value.item().declare(&item));

                memset(&item, 0, sizeof(item));

                err = x->$name.next(x->$name.ctx, &item);

                if (err <= 0)
                    break;

                err = $put;

                if (err < 0)
                    return err;
            }

            if (err < 0)
                return err;
        }
    }

    pub(super) fn statement(&self) -> c::Tokens {
        let name = &self.name;

        match &self.form {
            Form::List(Flow::Push(pusher)) => quote! {
                if (!x->$name.each)
                    return -EINVAL;

                err = x->$name.each(x->$name.ctx, $pusher, msg);

                if (err < 0)
                    return err;
            },
            Form::List(Flow::Values(each)) => quote! {
                err = $each(x->$name.ctx, msg, $(&self.constant));

                if (err < 0)
                    return err;
            },
            Form::List(Flow::Pull) => self.pulled(),
            Form::Required | Form::Optional => quote! {
                err = $(self.expression());

                if (err < 0)
                    return err;
            },
        }
    }
}
