use crate::{
    Error,
    family::{Family, lower},
    place::Place,
    policy::{Policy, Side, nla::Nla},
    read::{self, Attribute, Slot, presence},
    text::{Ident, Names},
    uapi,
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::Strict,
};

enum Kind {
    Value(c::Tokens),
    Pointer(&'static str),
}

impl Kind {
    fn declare(&self, name: &Ident) -> c::Tokens {
        match self {
            Self::Value(x) => quote!($x $name),
            Self::Pointer(x) => quote!($(*x) *$name),
        }
    }

    fn out(&self) -> c::Tokens {
        match self {
            Self::Value(x) => quote!($x *x),
            Self::Pointer(x) => quote!($(*x) **x),
        }
    }
}

enum Get {
    Scalar {
        kind: c::Tokens,
        call: &'static str,
    },
    Big {
        kind: &'static str,
        call: &'static str,
        order: &'static str,
    },
    String,
    Binary(Ident),
    Nest,
}

const fn scalar(nla: Nla) -> Option<(&'static str, &'static str)> {
    match nla {
        Nla::U8 => Some(("u8", "nla_get_u8")),
        Nla::U16 => Some(("u16", "nla_get_u16")),
        Nla::U32 => Some(("u32", "nla_get_u32")),
        Nla::U64 => Some(("u64", "nla_get_u64")),
        Nla::S8 => Some(("s8", "nla_get_s8")),
        Nla::S16 => Some(("s16", "nla_get_s16")),
        Nla::S32 => Some(("s32", "nla_get_s32")),
        Nla::S64 => Some(("s64", "nla_get_s64")),
        Nla::Uint => Some(("u64", "nla_get_uint")),
        Nla::Sint => Some(("s64", "nla_get_sint")),
        Nla::Be16 | Nla::Be32 | Nla::NulString | Nla::Binary | Nla::Flag | Nla::Nested => None,
    }
}

impl Get {
    fn new(nla: Nla, named: Option<Ident>, bytes: &Ident) -> Option<Self> {
        let scalar = scalar(nla).map(|(kind, call)| {
            let kind = match (nla, named) {
                (Nla::Uint | Nla::Sint, _) | (_, None) => quote!($kind),
                (_, Some(x)) => quote!(enum $(&x)),
            };

            Self::Scalar { kind, call }
        });

        match nla {
            Nla::Be16 => Some(Self::Big {
                kind: "u16",
                call: "nla_get_be16",
                order: "be16_to_cpu",
            }),
            Nla::Be32 => Some(Self::Big {
                kind: "u32",
                call: "nla_get_be32",
                order: "be32_to_cpu",
            }),
            Nla::NulString => Some(Self::String),
            Nla::Binary => Some(Self::Binary(bytes.clone())),
            Nla::Nested => Some(Self::Nest),
            Nla::Flag => None,
            Nla::U8
            | Nla::U16
            | Nla::U32
            | Nla::U64
            | Nla::S8
            | Nla::S16
            | Nla::S32
            | Nla::S64
            | Nla::Uint
            | Nla::Sint => scalar,
        }
    }

    fn kind(&self) -> Kind {
        match self {
            Self::Scalar { kind, .. } => Kind::Value(kind.clone()),
            Self::Big { kind, .. } => Kind::Value(quote!($(*kind))),
            Self::String => Kind::Pointer("const char"),
            Self::Binary(x) => Kind::Value(quote!(struct $x)),
            Self::Nest => Kind::Pointer("const struct nlattr"),
        }
    }

    fn value(&self, a: &c::Tokens) -> c::Tokens {
        match self {
            Self::Scalar { call, .. } => quote!($(*call)($a)),
            Self::Big { call, order, .. } => quote!($(*order)($(*call)($a))),
            Self::String => quote!(nla_data($a)),
            Self::Binary(x) => quote!((struct $x){ nla_data($a), nla_len($a) }),
            Self::Nest => a.clone(),
        }
    }

    const fn binary(&self) -> bool {
        matches!(self, Self::Binary(_))
    }
}

struct Field {
    attribute: Box<Attribute>,
    get: Option<Get>,
    next: Option<Ident>,
}

impl Field {
    fn listed(&self) -> bool {
        self.next.is_some()
    }

    fn declare(&self, cursor: &Ident) -> Option<c::Tokens> {
        let field = &self.attribute.field;

        match (&self.get, self.listed()) {
            (None, _) => None,
            (Some(_), true) => Some(quote!(struct $cursor $field;)),
            (Some(get), false) => Some(quote!($(get.kind().declare(field));)),
        }
    }

    fn fill(&self) -> c::Tokens {
        let field = &self.attribute.field;
        let a = quote!(tb[$(&self.attribute.constant)]);

        let value = match (&self.get, self.listed()) {
            (None, _) => None,
            (Some(_), true) => Some(quote!(all)),
            (Some(get), false) => Some(get.value(&a)),
        };

        quote! {
            if ($(&a)) {
                $(self.attribute.present("x")) = 1;
                $(if let Some(value) = value => x->$field = $value;)
            }
        }
    }

    fn next(&self, cursor: &Cursor) -> Option<c::Tokens> {
        let (Some(get), Some(name)) = (&self.get, &self.next) else {
            return None;
        };

        let tag = &cursor.tag;

        Some(quote! {
            static inline int $name(struct $tag *c, $(get.kind().out()))
            {
                const struct nlattr *a = $(&cursor.next)(c, $(&self.attribute.constant));

                if (!a)
                    return 0;

                *x = $(get.value(&quote!(a)));

                return 1;
            }
        })
    }
}

#[derive(Clone, Copy)]
pub(super) enum Source {
    Message,
    Nest,
}

pub(super) struct Reader {
    tag: Ident,
    parse: Ident,
    source: Source,
    policy: Ident,
    max: Ident,
    presence: c::Tokens,
    fields: Vec<Field>,
}

impl Reader {
    pub(super) fn new<'s>(
        x: &Family<'s>,
        (tag, source): (Ident, Source),
        (policy, set): (&Policy, &Set<'s, Strict>),
        attributes: &[&Attr<'s, Strict>],
        shared: &Shared,
    ) -> Result<Self, Error> {
        let mut fields = vec![];

        for a in attributes {
            let Slot::Attribute(attribute) = Attribute::slot(x, set, a, Side::Request)? else {
                continue;
            };

            let get = Get::new(attribute.nla(), uapi::named(x, a)?, &shared.bytes);

            let next = match (&get, attribute.multi) {
                (Some(_), true) => Some(attribute.next(&tag)),
                (Some(_) | None, _) => None,
            };

            fields.push(Field {
                attribute,
                get,
                next,
            });
        }

        let parse = match source {
            Source::Message => read::parse(&tag),
            Source::Nest => read::parse_nest(&tag),
        };

        Ok(Self {
            presence: presence(&set.spec.name, fields.iter().map(|x| x.attribute.as_ref()))?,
            parse,
            source,
            policy: policy.name.clone(),
            max: policy.max.clone(),
            tag,
            fields,
        })
    }

    fn listed(&self) -> bool {
        self.fields.iter().any(Field::listed)
    }

    fn binary(&self) -> bool {
        self.fields
            .iter()
            .any(|x| x.get.as_ref().is_some_and(Get::binary))
    }

    fn render(&self, cursor: &Cursor, strict: &Ident) -> c::Tokens {
        let tag = &self.tag;
        let max = &self.max;
        let policy = &self.policy;

        let (from, (start, length), call) = match self.source {
            Source::Message => (
                quote!(const struct nlmsghdr *nlh),
                (
                    quote!(nlmsg_attrdata(nlh, GENL_HDRLEN)),
                    quote!(nlmsg_attrlen(nlh, GENL_HDRLEN)),
                ),
                quote!(nlmsg_parse(nlh, GENL_HDRLEN, tb, $max, $policy, extack)),
            ),
            Source::Nest => (
                quote!(const struct nlattr *nest),
                (quote!(nla_data(nest)), quote!(nla_len(nest))),
                quote!(nla_parse_nested(tb, $max, nest, $policy, extack)),
            ),
        };

        let repeat: Vec<&Ident> = self
            .fields
            .iter()
            .filter(|x| x.attribute.multi)
            .map(|x| &x.attribute.constant)
            .collect();

        let table = match repeat.is_empty() {
            true => quote!(NULL),
            false => quote!(repeat),
        };

        quote! {
            struct $tag {
                $(&self.presence)
                $(for x in self.fields.iter().filter_map(|x| x.declare(&cursor.tag)) join ($['\r']) => $x)
            };

            static inline int $(&self.parse)($from, struct $tag *x, struct netlink_ext_ack *extack)
            {
                struct nlattr *tb[$max + 1];
                $(if !repeat.is_empty() => static const u8 repeat[$max + 1] = { $(for x in &repeat join (, ) => [$(*x)] = 1) };)
                $(if self.listed() => struct $(&cursor.tag) all = { $(&start), $(&length) };)
                int err;

                err = $strict($start, $length, $max, $policy, $table, tb, extack);

                if (err)
                    return err;

                err = $call;

                if (err)
                    return err;

                memset(x, 0, sizeof(*x));

                $(for x in &self.fields join ($['\n']) => $(x.fill()))

                return 0;
            }
            $(for x in self.fields.iter().filter_map(|x| x.next(cursor)) => $['\n']$x)
        }
    }
}

impl Names for Reader {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.parse.clone()]
            .into_iter()
            .chain(self.fields.iter().filter_map(|x| x.next.clone()))
    }
}

struct Cursor {
    tag: Ident,
    next: Ident,
}

pub(super) struct Shared {
    cursor: Cursor,
    bytes: Ident,
    strict: Ident,
}

impl Shared {
    pub(super) fn new(x: &Family<'_>) -> Result<Self, Error> {
        let family = lower(&x.spec().name);
        let place = || Place::Reader(Box::new(Place::Family(x.spec().name.clone())));
        let tag = Ident::new(place(), format!("{family}_nl_cursor"))?;

        Ok(Self {
            cursor: Cursor {
                next: tag.between("", "_next"),
                tag,
            },
            bytes: Ident::new(place(), format!("{family}_nl_bytes"))?,
            strict: Ident::new(place(), format!("{family}_nl_strict"))?,
        })
    }
}

pub(super) struct Readers {
    shared: Shared,
    records: Vec<Reader>,
}

impl Readers {
    pub(super) const fn new(shared: Shared, records: Vec<Reader>) -> Self {
        Self { shared, records }
    }

    fn cursor(&self) -> Option<&Cursor> {
        self.records
            .iter()
            .any(Reader::listed)
            .then_some(&self.shared.cursor)
    }

    fn strict(&self) -> Option<&Ident> {
        (!self.records.is_empty()).then_some(&self.shared.strict)
    }

    fn bytes(&self) -> Option<&Ident> {
        self.records
            .iter()
            .any(Reader::binary)
            .then_some(&self.shared.bytes)
    }

    pub(super) fn tags(&self) -> impl Iterator<Item = Ident> {
        self.records
            .iter()
            .map(|x| x.tag.clone())
            .chain(self.cursor().map(|x| x.tag.clone()))
            .chain(self.bytes().cloned())
    }

    pub(super) fn render(&self) -> impl Iterator<Item = c::Tokens> {
        let cursor = &self.shared.cursor;
        let strict = &self.shared.strict;

        let bytes = self.bytes().map(|x| {
            quote! {
                struct $x {
                    const void *data;
                    u16 len;
                };
            }
        });

        let stream = self.cursor().map(|x| {
            let tag = &x.tag;

            quote! {
                struct $tag {
                    const struct nlattr *pos;
                    int rem;
                };

                static inline const struct nlattr *$(&x.next)(struct $tag *c, int type)
                {
                    while (nla_ok(c->pos, c->rem)) {
                        const struct nlattr *a = c->pos;

                        c->pos = nla_next(a, &c->rem);

                        if (nla_type(a) == type)
                            return a;
                    }

                    return NULL;
                }
            }
        });

        let check = self.strict().map(|x| {
            quote! {
                static inline int $x(const struct nlattr *head, int len, int maxtype, const struct nla_policy *policy, const u8 *repeat, struct nlattr **seen, struct netlink_ext_ack *extack)
                {
                    const struct nlattr *a;
                    int rem;

                    memset(seen, 0, sizeof(*seen) * (maxtype + 1));

                    nla_for_each_attr(a, head, len, rem) {
                        int type = nla_type(a);

                        if (type > maxtype || policy[type].type == NLA_UNSPEC) {
                            NL_SET_BAD_ATTR(extack, a);
                            NL_SET_ERR_MSG(extack, "unknown attribute");
                            return -EINVAL;
                        }

                        if ((a->nla_type & NLA_F_NESTED) && policy[type].type != NLA_NESTED) {
                            NL_SET_BAD_ATTR(extack, a);
                            NL_SET_ERR_MSG(extack, "nested flag on a scalar attribute");
                            return -EINVAL;
                        }

                        if (seen[type] && !(repeat && repeat[type])) {
                            NL_SET_BAD_ATTR(extack, a);
                            NL_SET_ERR_MSG(extack, "duplicate attribute");
                            return -EINVAL;
                        }

                        seen[type] = (struct nlattr *)a;
                    }

                    return 0;
                }
            }
        });

        bytes
            .into_iter()
            .chain(stream)
            .chain(check)
            .chain(self.records.iter().map(move |x| x.render(cursor, strict)))
    }
}

impl Names for Readers {
    fn names(&self) -> impl Iterator<Item = Ident> {
        self.cursor()
            .map(|x| x.next.clone())
            .into_iter()
            .chain(self.strict().cloned())
            .chain(self.records.iter().flat_map(Names::names))
    }
}
