use crate::{
    Error,
    family::{Family, Mode, lower, unsupported},
    place::Place,
    policy::{Side, nla::Nla},
    read::{Attribute, Slot, presence},
    text::{Ident, Names},
    user::{
        attribute::{Type, slot},
        stem,
    },
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::Strict,
};

struct Nest {
    tag: Ident,
    nest: Ident,
    size: Ident,
}

enum Put {
    Fixed,
    Uint,
    Sint,
    Be16,
    Be32,
    Flag,
    String,
    Binary,
    Nest(Box<Nest>),
}

#[derive(Clone, Copy)]
enum Pass {
    Put,
    Size,
}

struct Field {
    attribute: Box<Attribute>,
    put: Put,
}

impl Field {
    fn new(x: &Family<'_>, place: Place, attribute: Box<Attribute>) -> Result<Self, Error> {
        let put = match (attribute.nla(), &attribute.nested) {
            (
                Nla::U8 | Nla::U16 | Nla::U32 | Nla::U64 | Nla::S8 | Nla::S16 | Nla::S32 | Nla::S64,
                _,
            ) => Put::Fixed,
            (Nla::Uint, _) => Put::Uint,
            (Nla::Sint, _) => Put::Sint,
            (Nla::Be16, _) => Put::Be16,
            (Nla::Be32, _) => Put::Be32,
            (Nla::Flag, _) => Put::Flag,
            (Nla::NulString, _) => Put::String,
            (Nla::Binary, _) => Put::Binary,
            (Nla::Nested, Some(set)) => Put::Nest(Box::new(Nest {
                tag: Ident::new(place.clone(), format!("{}_req", stem(x, set)))?,
                nest: Ident::new(place.clone(), format!("{}_nest", stem(x, set)))?,
                size: Ident::new(place, format!("{}_size", stem(x, set)))?,
            })),
            (Nla::Nested, None) => {
                return Err(unsupported(
                    place,
                    "a nest with no `nested-attributes` in a request",
                ));
            }
        };

        Ok(Self { attribute, put })
    }

    fn kind(&self) -> Option<Type> {
        match &self.put {
            Put::Nest(x) => Some(Type::Request(x.tag.clone())),
            _ => self.attribute.nla().reply(),
        }
    }

    fn declare(&self) -> Option<c::Tokens> {
        let kind = self.kind()?;
        let field = &self.attribute.field;

        Some(match self.attribute.multi {
            true => quote!(struct { $(kind.items()); size_t count; } $field;),
            false => quote!($(kind.declare(field));),
        })
    }

    fn write(&self, v: &c::Tokens) -> (c::Tokens, c::Tokens) {
        let constant = &self.attribute.constant;

        match &self.put {
            Put::Fixed => (
                quote!(netlinker_put(m, $constant, &$v, sizeof($v))),
                quote!(sizeof($v)),
            ),
            Put::Uint => (
                quote!(netlinker_put_uint(m, $constant, $v)),
                quote!(sizeof($v)),
            ),
            Put::Sint => (
                quote!(netlinker_put_sint(m, $constant, $v)),
                quote!(sizeof($v)),
            ),
            Put::Be16 => (
                quote!(netlinker_put_be16(m, $constant, $v)),
                quote!(sizeof($v)),
            ),
            Put::Be32 => (
                quote!(netlinker_put_be32(m, $constant, $v)),
                quote!(sizeof($v)),
            ),
            Put::Flag => (quote!(netlinker_put_flag(m, $constant)), quote!(0)),
            Put::String => (
                quote!(netlinker_put_string(m, $constant, $v)),
                quote!(strlen($v) + 1),
            ),
            Put::Binary => (
                quote!(netlinker_put(m, $constant, $v.data, $v.len)),
                quote!($v.len),
            ),
            Put::Nest(x) => (quote!($(&x.nest)(m, $constant, $v)), quote!($(&x.size)($v))),
        }
    }

    fn statement(&self, pass: Pass) -> c::Tokens {
        let field = &self.attribute.field;
        let present = self.attribute.present("req");

        let value = match (self.attribute.multi, &self.put) {
            (false, _) => quote!(req->$field),
            (true, Put::Nest(_)) => quote!(&req->$field.items[i]),
            (true, _) => quote!(req->$field.items[i]),
        };

        let (put, len) = self.write(&value);

        match (self.attribute.multi, pass) {
            (false, Pass::Put) => quote! {
                if ($present && $put < 0)
                    return -EMSGSIZE;
            },
            (false, Pass::Size) => quote! {
                if ($present)
                    n = netlinker_add(n, $len);
            },
            (true, Pass::Put) => quote! {
                for (size_t i = 0; $present && i < req->$field.count; i++)
                    if ($put < 0)
                        return -EMSGSIZE;
            },
            (true, Pass::Size) => quote! {
                for (size_t i = 0; $present && i < req->$field.count && n <= NETLINKER_REQUEST; i++)
                    n = netlinker_add(n, $len);
            },
        }
    }
}

pub(super) struct Request {
    tag: Ident,
    put: Ident,
    size: Ident,
    nest: Option<Ident>,
    presence: c::Tokens,
    fields: Vec<Field>,
}

impl Request {
    fn new<'a, 's: 'a>(
        x: &Family<'s>,
        (stem, place): (String, Place),
        set: &Set<'s, Strict>,
        attributes: impl IntoIterator<Item = &'a Attr<'s, Strict>>,
        nested: bool,
    ) -> Result<Self, Error> {
        let mut fields = vec![];

        for a in attributes {
            if let Slot::Attribute(attribute) = slot(x, set, a, Side::Request)? {
                let place = Place::Attribute(set.spec.name.clone(), a.spec.name.clone());

                fields.push(Field::new(x, place, attribute)?);
            }
        }

        Ok(Self {
            tag: Ident::new(place.clone(), format!("{stem}_req"))?,
            put: Ident::new(place.clone(), format!("{stem}_put"))?,
            size: Ident::new(place.clone(), format!("{stem}_size"))?,
            nest: nested
                .then(|| Ident::new(place, format!("{stem}_nest")))
                .transpose()?,
            presence: presence(&set.spec.name, fields.iter().map(|x| x.attribute.as_ref()))?,
            fields,
        })
    }

    pub(super) fn nested<'s>(
        x: &Family<'s>,
        name: &str,
        set: &Set<'s, Strict>,
    ) -> Result<Self, Error> {
        let stem = stem(x, name);

        Self::new(
            x,
            (stem, Place::Set(name.to_owned())),
            set,
            set.attributes(),
            true,
        )
    }

    pub(super) fn operation<'s>(
        x: &Family<'s>,
        (operation, mode): (&str, Mode),
        set: &Set<'s, Strict>,
        attributes: &[&Attr<'s, Strict>],
    ) -> Result<Self, Error> {
        let stem = format!("{}_nl_{}_{mode}", lower(&x.spec().name), lower(operation));
        let place = Place::Request(mode, operation.to_owned());

        Self::new(x, (stem, place), set, attributes.iter().copied(), false)
    }

    pub(super) const fn tag(&self) -> &Ident {
        &self.tag
    }

    pub(super) const fn put(&self) -> &Ident {
        &self.put
    }

    pub(super) const fn size(&self) -> &Ident {
        &self.size
    }

    pub(super) fn render(&self) -> c::Tokens {
        let tag = &self.tag;
        let put = &self.put;
        let size = &self.size;

        quote! {
            struct $tag {
                $(&self.presence)
                $(for x in self.fields.iter().filter_map(Field::declare) join ($['\r']) => $x)
            };

            static inline size_t $size(const struct $tag *req)
            {
                size_t n = 0;

                $(for x in &self.fields join ($['\r']) => $(x.statement(Pass::Size)))

                return n;
            }

            static inline int $put(struct nl_msg *m, const struct $tag *req)
            {
                $(for x in &self.fields join ($['\r']) => $(x.statement(Pass::Put)))

                return 0;
            }
            $(if let Some(nest) = &self.nest {
                $['\n']
                static inline int $nest(struct nl_msg *m, int type, const struct $tag *req)
                {
                    struct nlattr *n = netlinker_nest(m, type);

                    if (!n || $put(m, req) < 0)
                        return -EMSGSIZE;

                    return netlinker_nest_end(m, n);
                }
            })
        }
    }
}

impl Names for Request {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.put.clone(), self.size.clone()]
            .into_iter()
            .chain(self.nest.clone())
    }
}
