use crate::{
    Error,
    family::Family,
    place::Place,
    text::{Ident, Names, unique},
    user::attribute::{Attribute, Slot},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{resolve::Set, spec::Strict};

pub(super) struct Reply {
    tag: Ident,
    each: Ident,
    parse: Ident,
    nest: Ident,
    slots: Vec<Slot>,
}

const PRESENT: &str = "present";

impl Reply {
    pub(super) fn new(x: &Family<'_>, stem: String, set: &Set<'_, Strict>) -> Result<Self, Error> {
        let place = || Place::Set(set.spec.name.clone());

        let slots = set
            .attributes()
            .map(|a| Attribute::slot(x, set, a, &stem))
            .collect::<Result<Vec<_>, Error>>()?;

        let reply = Self {
            tag: Ident::new(place(), stem.clone())?,
            each: Ident::new(place(), format!("{stem}_attr"))?,
            parse: Ident::new(place(), format!("{stem}_parse"))?,
            nest: Ident::new(place(), format!("{stem}_parse_nest"))?,
            slots,
        };

        if reply.attributes().next().is_none() {
            return Err(Error::EmptyReply {
                set: set.spec.name.clone(),
            });
        }

        unique(
            [Ident::new(
                Place::Presence(set.spec.name.clone()),
                PRESENT.to_owned(),
            )?]
            .into_iter()
            .chain(reply.attributes().map(|a| a.field.clone())),
        )?;

        Ok(reply)
    }

    pub(super) const fn tag(&self) -> &Ident {
        &self.tag
    }

    fn attributes(&self) -> impl Iterator<Item = &Attribute> {
        self.slots.iter().filter_map(|x| match x {
            Slot::Attribute(a) => Some(a.as_ref()),
            Slot::Filler(_) => None,
        })
    }

    fn declare(&self) -> c::Tokens {
        let field = |a: &Attribute| match (&a.next, a.nla().reply()) {
            (Some(_), _) => Some(quote!(struct netlinker_cursor $(&a.field);)),
            (None, Some(x)) => Some(quote!($(x.declare(&a.field));)),
            (None, None) => None,
        };

        quote! {
            struct $(&self.tag) {
                struct {
                    $(for a in self.attributes() join ($['\r']) => unsigned int $(&a.field) : 1;)
                } $PRESENT;
                $(for x in self.attributes().filter_map(field) join ($['\r']) => $x)
            };
        }
    }

    fn case(a: &Attribute) -> c::Tokens {
        let field = &a.field;

        match (&a.next, a.nla().reply()) {
            (Some(_), Some(x)) => quote! {
                case $(&a.constant): {
                    $(x.declare("v"));

                    x->$PRESENT.$field = 1;

                    if ($(a.bad(&quote!(&v), &quote!(v))))
                        return -EPROTO;

                    return netlinker_mark(&x->$field, a, rest);
                }
            },
            _ => quote! {
                case $(&a.constant):
                    x->$PRESENT.$field = 1;

                    return $(a.bad(&quote!(&x->$field), &quote!(x->$field))) ? -EPROTO : 0;
            },
        }
    }

    fn each(&self) -> c::Tokens {
        let case = |x: &Slot| match x {
            Slot::Attribute(a) => Self::case(a),
            Slot::Filler(constant) => quote! {
                case $constant:
                    return 0;
            },
        };

        quote! {
            static inline int $(&self.each)(const struct nlattr *a, int rest, void *arg)
            {
                struct $(&self.tag) *x = arg;

                (void)rest;

                switch (nla_type(a)) {
                $(for x in &self.slots join ($['\r']) => $(case(x)))
                default:
                    return -EPROTO;
                }
            }
        }
    }

    fn next(&self, a: &Attribute, name: &Ident) -> Option<c::Tokens> {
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

    pub(super) fn render(&self) -> c::Tokens {
        let tag = &self.tag;
        let each = &self.each;

        let nexts = self
            .attributes()
            .filter_map(|a| a.next.as_ref().and_then(|name| self.next(a, name)));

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
            $(for x in nexts => $['\n']$x)
        }
    }
}

impl Names for Reply {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.each.clone(), self.parse.clone(), self.nest.clone()]
            .into_iter()
            .chain(self.attributes().filter_map(|a| a.next.clone()))
    }
}
