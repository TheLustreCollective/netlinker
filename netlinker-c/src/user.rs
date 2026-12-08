mod attribute;
mod call;
mod event;
mod name;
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
use call::{Call, Read};
use event::Event;
use genco::{lang::c, prelude::*};
use name::Name;
use netlinker_build::{
    resolve::{Kind, Op},
    spec::{Operation, Strict, SubOperation},
};
use reply::Reply;
use request::Request;
use std::collections::BTreeSet;

pub(crate) struct Header<'x> {
    uapi: &'x Include,
    runtime: &'x Include,
    guard: Ident,
    taken: Vec<Ident>,
    names: Vec<Name>,
    requests: Vec<Request>,
    replies: Vec<Reply>,
    event: Option<Event>,
    calls: Vec<Call>,
}

impl Names for Header<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.taken.iter().cloned())
            .chain(self.names.iter().flat_map(Names::names))
            .chain(self.requests.iter().flat_map(Names::names))
            .chain(self.replies.iter().flat_map(Names::names))
            .chain(self.event.iter().flat_map(Names::names))
            .chain(self.calls.iter().flat_map(Names::names))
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

            #include <linux/netlink.h>
            #include <netlink/attr.h>
            #include <netlink/msg.h>

            #include <$(self.uapi)>
            #include <$(self.runtime)>
        };

        Ok([includes]
            .into_iter()
            .chain(self.names.iter().map(Name::render))
            .chain(self.requests.iter().map(Request::render))
            .chain(self.replies.iter().map(Reply::render))
            .chain(self.event.iter().map(Event::render))
            .chain(self.calls.iter().map(Call::render))
            .collect())
    }
}

fn refused(x: &Op<'_, Strict>) -> Result<(), Error> {
    let op = x.spec;

    first_present(
        &[
            ("`notify` in the user header", op.notify.is_some()),
            (
                "`event` in the user header",
                x.kind() == Kind::Call && op.event.is_some(),
            ),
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

fn reads(x: &Operation<Strict>) -> bool {
    [&x.r#do, &x.dump]
        .into_iter()
        .any(|sub| sub.as_ref().is_some_and(replied))
}

fn sized<'n>(x: &Family<'_>, names: &'n [String]) -> Result<BTreeSet<&'n str>, Error> {
    const SETTING: &str = "the `sized_reads` setting";

    let mut out = BTreeSet::new();

    for name in names {
        let op = x.resolved.operation(name).ok_or_else(|| Error::Reference {
            place: SETTING.to_owned(),
            kind: "operation",
            name: name.clone(),
        })?;

        if !reads(op.spec) {
            return Err(unsupported(
                Place::Operation(name.clone()),
                "the `sized_reads` setting on an operation with no reply",
            ));
        }

        if !out.insert(name.as_str()) {
            return Err(netlinker_build::Error::Repeated {
                place: SETTING.to_owned(),
                kind: "operation",
                name: name.clone(),
            }
            .into());
        }
    }

    Ok(out)
}

fn stem(x: &Family<'_>, set: &str) -> String {
    format!("{}_nl_{}", lower(&x.spec().name), lower(set))
}

fn roots<'s>(x: &'s Family<'s>) -> Result<Vec<(String, &'s String)>, Error> {
    let mut out = vec![];

    for op in x.resolved.operations() {
        refused(op)?;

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

pub(crate) fn render(
    x: &Family<'_>,
    runtime: &Include,
    sized_reads: &[String],
) -> Result<String, Error> {
    first_present(
        &[(
            "`mcast-groups` in the user header",
            x.spec().mcast_groups.is_some(),
        )],
        |construct| unsupported(Place::Spec, construct),
    )?;

    let uapi = uapi::header(x, false)?;
    let requested = policy::requests(x)?;

    let nested = requested
        .nested
        .iter()
        .map(|(name, nest)| Request::nested(x, name, nest.set))
        .collect::<Result<Vec<_>, Error>>()?;

    let operations = requested
        .operations
        .iter()
        .map(|r| {
            let request = Request::operation(x, (r.operation, r.mode), r.set, &r.attributes)?;

            Ok(((r.operation, r.mode), request))
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let replies = nest::sets(x, roots(x)?)?
        .into_iter()
        .map(|(name, nest)| Reply::new(x, stem(x, name), nest.set))
        .collect::<Result<Vec<_>, Error>>()?;

    let event = Event::new(x)?;
    let sized = sized(x, sized_reads)?;

    let calls = x
        .resolved
        .operations()
        .map(|op| {
            let read = match sized.contains(&op.spec.name.as_str()) {
                true => Read::Sized,
                false => Read::Fixed,
            };

            Call::new(x, op.spec, event.as_ref().map(Event::name), read, |mode| {
                operations
                    .iter()
                    .find(|(key, _)| *key == (op.spec.name.as_str(), mode))
                    .map(|(_, request)| request)
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let requests: Vec<Request> = nested
        .into_iter()
        .chain(operations.into_iter().map(|(_, request)| request))
        .collect();

    unique(
        uapi.tags()
            .chain(requests.iter().map(|x| x.tag().clone()))
            .chain(replies.iter().map(|x| x.tag().clone()))
            .chain(calls.iter().filter_map(|x| x.tag().cloned())),
    )?;

    x.file(&Header {
        uapi: &x.header,
        runtime,
        guard: Family::guard(Place::UserGuard, format!("{}_NL_USER_H", x.upper()))?,
        taken: uapi.names().collect(),
        names: Name::all(&uapi)?,
        requests,
        replies,
        event,
        calls,
    })
}
