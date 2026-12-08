use crate::{
    Error,
    text::{Ident, Names, Quoted},
    uapi,
};
use genco::{lang::c, prelude::*};
use std::collections::BTreeSet;

pub(super) struct Name {
    name: Ident,
    tag: Ident,
    cases: Vec<(Ident, Quoted)>,
}

impl Name {
    pub(super) fn all(uapi: &uapi::Header<'_>) -> Result<Vec<Self>, Error> {
        uapi.enums()
            .map(|(tag, members)| {
                let mut seen = BTreeSet::new();

                let cases = members
                    .iter()
                    .filter(|x| seen.insert(x.value))
                    .map(|x| {
                        Ok((
                            x.name.clone(),
                            Quoted::new(x.name.place().clone(), x.entry)?,
                        ))
                    })
                    .collect::<Result<_, Error>>()?;

                Ok(Self {
                    name: tag.between("", "_str"),
                    tag: tag.clone(),
                    cases,
                })
            })
            .collect()
    }

    pub(super) fn render(&self) -> c::Tokens {
        quote! {
            static inline const char *$(&self.name)(enum $(&self.tag) x)
            {
                switch (x) {
                $(for (case, text) in &self.cases join ($['\r']) =>
                    case $case:
                        return $text;
                )
                default:
                    return NULL;
                }
            }
        }
    }
}

impl Names for Name {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}
