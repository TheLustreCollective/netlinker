use crate::{
    Error,
    family::Family,
    place::Place,
    policy::Side,
    text::{Ident, Names},
    user::attribute::{Attribute, Slot, presence},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{resolve::Set, spec::Strict};

enum Read {
    Filler(Ident),
    One(Box<Attribute>),
    Many(Box<Attribute>, Ident),
}

impl Read {
    fn new(stem: &str, x: Slot) -> Self {
        match x {
            Slot::Filler(constant) => Self::Filler(constant),
            Slot::Attribute(a) if a.multi => {
                let next = a.field.between(&format!("{stem}_"), "_next");

                Self::Many(a, next)
            }
            Slot::Attribute(a) => Self::One(a),
        }
    }

    fn attribute(&self) -> Option<&Attribute> {
        match self {
            Self::Filler(_) => None,
            Self::One(a) | Self::Many(a, _) => Some(a),
        }
    }

    fn field(&self) -> Option<c::Tokens> {
        match self {
            Self::Filler(_) => None,
            Self::Many(a, _) => Some(quote!(struct netlinker_cursor $(&a.field);)),
            Self::One(a) => a.nla().reply().map(|x| quote!($(x.declare(&a.field));)),
        }
    }

    fn case(&self) -> c::Tokens {
        match self {
            Self::Filler(constant) => quote! {
                case $constant:
                    return 0;
            },
            Self::One(a) => {
                let field = &a.field;

                quote! {
                    case $(&a.constant):
                        $(a.present("x")) = 1;

                        return $(a.bad(&quote!(&x->$field), &quote!(x->$field))) ? -EPROTO : 0;
                }
            }
            Self::Many(a, _) => {
                let field = &a.field;

                quote! {
                    case $(&a.constant): {
                        $(a.nla().reply().map(|x| x.declare("v")));

                        $(a.present("x")) = 1;

                        if ($(a.bad(&quote!(&v), &quote!(v))))
                            return -EPROTO;

                        return netlinker_mark(&x->$field, a, rest);
                    }
                }
            }
        }
    }

    fn next(&self) -> Option<c::Tokens> {
        let Self::Many(a, name) = self else {
            return None;
        };

        let x = a.nla().reply()?;

        Some(quote! {
            static inline int $name(struct netlinker_cursor *c, $(x.out()))
            {
                const struct nlattr *a = netlinker_next(c, $(&a.constant));

                if (!a)
                    return 0;

                return $(a.bad(&quote!(out), &quote!((*out)))) ? -EPROTO : 1;
            }
        })
    }
}

pub(super) struct Reply {
    tag: Ident,
    each: Ident,
    parse: Ident,
    nest: Ident,
    presence: c::Tokens,
    reads: Vec<Read>,
}

impl Reply {
    pub(super) fn new(x: &Family<'_>, stem: String, set: &Set<'_, Strict>) -> Result<Self, Error> {
        let place = || Place::Set(set.spec.name.clone());

        let reads = set
            .attributes()
            .map(|a| Ok(Read::new(&stem, Attribute::slot(x, set, a, Side::Reply)?)))
            .collect::<Result<Vec<_>, Error>>()?;

        let attributes = reads.iter().filter_map(Read::attribute);

        if attributes.clone().next().is_none() {
            return Err(Error::EmptyReply {
                set: set.spec.name.clone(),
            });
        }

        Ok(Self {
            tag: Ident::new(place(), stem.clone())?,
            each: Ident::new(place(), format!("{stem}_attr"))?,
            parse: Ident::new(place(), format!("{stem}_parse"))?,
            nest: Ident::new(place(), format!("{stem}_parse_nest"))?,
            presence: presence(&set.spec.name, attributes)?,
            reads,
        })
    }

    pub(super) const fn tag(&self) -> &Ident {
        &self.tag
    }

    fn declare(&self) -> c::Tokens {
        quote! {
            struct $(&self.tag) {
                $(&self.presence)
                $(for x in self.reads.iter().filter_map(Read::field) join ($['\r']) => $x)
            };
        }
    }

    fn each(&self) -> c::Tokens {
        quote! {
            static inline int $(&self.each)(const struct nlattr *a, int rest, void *arg)
            {
                struct $(&self.tag) *x = arg;

                (void)rest;

                switch (nla_type(a)) {
                $(for x in &self.reads join ($['\r']) => $(x.case()))
                default:
                    return -EPROTO;
                }
            }
        }
    }

    pub(super) fn render(&self) -> c::Tokens {
        let tag = &self.tag;
        let each = &self.each;

        quote! {
            $(self.declare())

            $(self.each())

            static inline int $(&self.parse)(const struct nlmsghdr *h, struct $tag *x)
            {
                memset(x, 0, sizeof(*x));

                return netlinker_parse(h, $each, x);
            }

            static inline int $(&self.nest)(const struct nlattr *nest, struct $tag *x)
            {
                memset(x, 0, sizeof(*x));

                return netlinker_parse_nest(nest, $each, x);
            }
            $(for x in self.reads.iter().filter_map(Read::next) => $['\n']$x)
        }
    }
}

impl Names for Reply {
    fn names(&self) -> impl Iterator<Item = Ident> {
        let nexts = self.reads.iter().filter_map(|x| match x {
            Read::Many(_, name) => Some(name.clone()),
            Read::Filler(_) | Read::One(_) => None,
        });

        [self.each.clone(), self.parse.clone(), self.nest.clone()]
            .into_iter()
            .chain(nexts)
    }
}
