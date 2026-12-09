use crate::{
    Error,
    family::{Family, lower},
    place::Place,
    policy::{Rule, Side, entry, nla::Nla},
    text::{Ident, unique},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::Strict,
};

pub(crate) struct Attribute {
    pub(crate) field: Ident,
    pub(crate) constant: Ident,
    pub(crate) multi: bool,
    pub(crate) nested: Option<String>,
    pub(crate) rule: Rule,
}

pub(crate) enum Slot {
    Attribute(Box<Attribute>),
    Filler(Ident),
}

const PRESENT: &str = "present";

impl Attribute {
    pub(crate) const fn nla(&self) -> Nla {
        self.rule.nla()
    }

    pub(crate) fn slot(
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

        Ok(Slot::Attribute(Box::new(Self {
            field: Ident::new(place(), lower(&a.spec.name))?,
            constant,
            multi: a.property(|x| x.multi_attr.as_ref()) == Some(&true),
            nested: a
                .property(|x| x.nested_attributes.as_ref())
                .map(|x| lower(x)),
            rule,
        })))
    }

    pub(crate) fn present(&self, owner: &str) -> c::Tokens {
        quote!($owner->$PRESENT.$(&self.field))
    }

    pub(crate) fn next(&self, tag: &Ident) -> Ident {
        self.field.between(&format!("{tag}_"), "_next")
    }
}

pub(crate) fn presence<'a>(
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

pub(crate) fn parse(tag: &Ident) -> Ident {
    tag.between("", "_parse")
}

pub(crate) fn parse_nest(tag: &Ident) -> Ident {
    tag.between("", "_parse_nest")
}
