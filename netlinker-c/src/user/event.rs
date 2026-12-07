use crate::{
    Error,
    family::{Family, lower},
    place::Place,
    text::{Ident, Names},
};
use genco::{lang::c, prelude::*};
use netlinker_build::resolve::Kind;

pub(super) struct Event {
    name: Ident,
    commands: Vec<Ident>,
}

impl Event {
    pub(super) fn new(x: &Family<'_>) -> Result<Option<Self>, Error> {
        let commands = x
            .resolved
            .operations()
            .filter(|op| op.kind() == Kind::Event && !op.is_event_with_do_or_dump())
            .map(|op| {
                x.commands()
                    .name(Place::Operation(op.spec.name.clone()), &op.spec.name)
            })
            .collect::<Result<Vec<_>, Error>>()?;

        if commands.is_empty() {
            return Ok(None);
        }

        let name = Ident::new(
            Place::Operations,
            format!("{}_nl_event", lower(&x.spec().name)),
        )?;

        Ok(Some(Self { name, commands }))
    }

    pub(super) const fn name(&self) -> &Ident {
        &self.name
    }

    pub(super) fn render(&self) -> c::Tokens {
        quote! {
            static inline int $(&self.name)(struct nlmsghdr *h, void *arg)
            {
                const struct genlmsghdr *g = nlmsg_data(h);

                (void)arg;

                if (nlmsg_datalen(h) < (int)GENL_HDRLEN)
                    return -EPROTO;

                switch (g->cmd) {
                $(for x in &self.commands join ($['\r']) => case $x:)
                    return 0;
                default:
                    return -EPROTO;
                }
            }
        }
    }
}

impl Names for Event {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}
