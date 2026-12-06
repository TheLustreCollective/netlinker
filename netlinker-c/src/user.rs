mod attribute;
mod reply;
mod request;

use crate::{
    Error,
    family::{self, Family, Mode, first_present, lower, unsupported},
    nest,
    place::Place,
    policy,
    text::{Ident, Include, Names, unique},
    uapi,
};
use genco::{lang::c, prelude::*};
use netlinker_build::spec::{Operation, Strict, SubOperation};
use reply::Reply;
use request::Request;

pub(crate) struct Header<'x> {
    uapi: &'x Include,
    runtime: &'x Include,
    guard: Ident,
    taken: Vec<Ident>,
    requests: Vec<Request>,
    replies: Vec<Reply>,
}

impl Names for Header<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.taken.iter().cloned())
            .chain(self.requests.iter().flat_map(Names::names))
            .chain(self.replies.iter().flat_map(Names::names))
    }
}

impl family::Header for Header<'_> {
    fn guard(&self) -> &Ident {
        &self.guard
    }

    fn body(&self) -> Result<Vec<c::Tokens>, Error> {
        let includes = quote! {
            #include <errno.h>
            #include <stddef.h>
            #include <stdint.h>
            #include <string.h>

            #include <netlink/attr.h>
            #include <netlink/msg.h>

            #include <$(self.uapi)>
            #include <$(self.runtime)>
        };

        Ok([includes]
            .into_iter()
            .chain(self.requests.iter().map(Request::render))
            .chain(self.replies.iter().map(Reply::render))
            .collect())
    }
}

fn refused(op: &Operation<Strict>) -> Result<(), Error> {
    first_present(
        &[
            ("`notify` in the user header", op.notify.is_some()),
            ("`event` in the user header", op.event.is_some()),
            ("`mcgrp` in the user header", op.mcgrp.is_some()),
        ],
        |construct| unsupported(Place::Operation(op.name.clone()), construct),
    )
}

fn replied(x: &SubOperation) -> bool {
    x.reply
        .as_ref()
        .and_then(|x| x.attributes.as_ref())
        .is_some_and(|names| !names.is_empty())
}

fn roots<'s>(x: &'s Family<'s>) -> Result<Vec<(String, &'s String)>, Error> {
    let mut out = vec![];

    for op in x.resolved.operations() {
        refused(op.spec)?;

        let place = || Place::Operation(op.spec.name.clone());

        for (mode, sub) in [(Mode::Do, &op.spec.r#do), (Mode::Dump, &op.spec.dump)] {
            if !sub.as_ref().is_some_and(replied) {
                continue;
            }

            let name = op
                .spec
                .attribute_set
                .as_ref()
                .ok_or_else(|| unsupported(place(), "a reply with no `attribute-set`"))?;

            out.push((format!("{}.{mode}", op.spec.name), name));
        }
    }

    Ok(out)
}

pub(crate) fn render(x: &Family<'_>, runtime: &Include) -> Result<String, Error> {
    first_present(
        &[(
            "`mcast-groups` in the user header",
            x.spec().mcast_groups.is_some(),
        )],
        |construct| unsupported(Place::Spec, construct),
    )?;

    let uapi = uapi::header(x, false)?;
    let family = lower(&x.spec().name);
    let requested = policy::requests(x)?;

    let requests = requested
        .nested
        .iter()
        .map(|(name, nest)| Request::nested(x, name, nest.set))
        .chain(
            requested
                .operations
                .iter()
                .map(|r| Request::operation(x, (r.operation, r.mode), r.set, &r.attributes)),
        )
        .collect::<Result<Vec<_>, Error>>()?;

    let replies = nest::sets(x, roots(x)?)?
        .into_iter()
        .map(|(name, nest)| Reply::new(x, format!("{family}_nl_{}", lower(name)), nest.set))
        .collect::<Result<Vec<_>, Error>>()?;

    unique(
        uapi.tags()
            .chain(requests.iter().map(|x| x.tag().clone()))
            .chain(replies.iter().map(|x| x.tag().clone())),
    )?;

    x.file(&Header {
        uapi: &x.header,
        runtime,
        guard: Family::guard(Place::UserGuard, format!("{}_NL_USER_H", x.upper()))?,
        taken: uapi.names().collect(),
        requests,
        replies,
    })
}
