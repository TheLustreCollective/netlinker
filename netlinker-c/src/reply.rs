mod field;
mod message;
mod record;
mod setting;
mod values;

use crate::{
    Error,
    family::{self, Family, Mode, first_present, lower, unsupported},
    nest,
    place::Place,
    text::{Ident, Include, Names, unique},
    uapi,
};
use genco::{lang::c, prelude::*};
pub(crate) use message::Message;
use netlinker_build::{
    resolve::{Attr, Kind, Op, Set},
    spec::Strict,
};
use ordermap::OrderMap;
use record::{Part, Record};
use setting::{Fill, Settings};
pub(crate) use setting::{Setting, Sides};
use std::collections::BTreeSet;

pub(crate) fn stem(x: &Family<'_>, name: &str) -> String {
    format!("{}_nl_{}", lower(&x.spec().name), lower(name))
}

pub(crate) enum Sent<T> {
    Do(T),
    Dump(T),
    Event(Option<T>),
}

impl<T> Sent<T> {
    const fn target(&self) -> Option<&T> {
        match self {
            Self::Do(x) | Self::Dump(x) => Some(x),
            Self::Event(x) => x.as_ref(),
        }
    }

    const fn as_ref(&self) -> Sent<&T> {
        match self {
            Self::Do(x) => Sent::Do(x),
            Self::Dump(x) => Sent::Dump(x),
            Self::Event(x) => Sent::Event(x.as_ref()),
        }
    }

    const fn fill(&self, dump: Fill) -> Fill {
        match self {
            Self::Dump(_) => dump,
            Self::Do(_) | Self::Event(_) => Fill::Whole,
        }
    }

    fn map<U>(self, f: impl FnOnce(T) -> U) -> Sent<U> {
        match self {
            Self::Do(x) => Sent::Do(f(x)),
            Self::Dump(x) => Sent::Dump(f(x)),
            Self::Event(x) => Sent::Event(x.map(f)),
        }
    }
}

struct Target<'s> {
    tag: Ident,
    attributes: &'s [String],
}

struct Plan<'s> {
    op: &'s Op<'s, Strict>,
    sent: Vec<Sent<Target<'s>>>,
}

fn listed(x: Option<&Vec<String>>) -> Option<&[String]> {
    x.map(Vec::as_slice).filter(|x| !x.is_empty())
}

fn plan<'s>(x: &Family<'s>, op: &'s Op<'s, Strict>) -> Result<Option<Plan<'s>>, Error> {
    let spec = op.spec;
    let place = || Place::Operation(spec.name.clone());

    first_present(
        &[
            ("`notify` in the reply header", spec.notify.is_some()),
            ("`mcgrp` in the reply header", spec.mcgrp.is_some()),
        ],
        |construct| unsupported(place(), construct),
    )?;

    let reply = |sub: &'s Option<netlinker_build::spec::SubOperation>| {
        listed(
            sub.as_ref()
                .and_then(|x| x.reply.as_ref())
                .and_then(|x| x.attributes.as_ref()),
        )
    };

    let tag = |suffix: &str| Ident::new(place(), format!("{}{suffix}_attrs", stem(x, &spec.name)));

    let sent = match op.kind() {
        Kind::Notification => return Ok(None),
        Kind::Event => vec![Sent::Event(
            listed(spec.event.as_ref().and_then(|x| x.attributes.as_ref()))
                .map(|attributes| {
                    Ok::<_, Error>(Target {
                        tag: tag("")?,
                        attributes,
                    })
                })
                .transpose()?,
        )],
        Kind::Call => {
            let (doit, dump) = (reply(&spec.r#do), reply(&spec.dump));
            let split = matches!((doit, dump), (Some(a), Some(b)) if a != b);

            let target = |mode: Mode, attributes| {
                let suffix = match split {
                    true => format!("_{mode}"),
                    false => String::new(),
                };

                Ok::<_, Error>(Target {
                    tag: tag(&suffix)?,
                    attributes,
                })
            };

            [
                doit.map(|x| target(Mode::Do, x).map(Sent::Do)),
                dump.map(|x| target(Mode::Dump, x).map(Sent::Dump)),
            ]
            .into_iter()
            .flatten()
            .collect::<Result<Vec<_>, Error>>()?
        }
    };

    Ok((!sent.is_empty()).then_some(Plan { op, sent }))
}

fn plans<'s>(x: &'s Family<'s>) -> Result<Vec<Plan<'s>>, Error> {
    x.resolved
        .operations()
        .filter_map(|op| plan(x, op).transpose())
        .collect()
}

pub(crate) fn messages(
    x: &Family<'_>,
    family: &Ident,
    settings: &[(String, Setting)],
) -> Result<Vec<Message>, Error> {
    let plans = plans(x)?;
    let tree = Tree::new(x, &plans)?;
    let settings = Settings::new(x, settings, |owner, attribute| tree.has(owner, attribute))?;
    let mut out = vec![];

    for plan in plans {
        let op = &plan.op.spec.name;
        let command = x.commands().name(Place::Operation(op.clone()), op)?;

        for sent in plan.sent {
            let fill = sent.fill(settings.fill(op));

            out.push(Message::new(
                x,
                op,
                (family, &command),
                sent.map(|x| x.tag),
                fill,
            )?);
        }
    }

    Ok(out)
}

struct Header<'x> {
    include: &'x Include,
    guard: Ident,
    taken: Vec<Ident>,
    binary: Option<Ident>,
    records: Vec<Part>,
}

impl Names for Header<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.taken.iter().cloned())
            .chain(self.records.iter().flat_map(Names::names))
    }
}

impl family::Header for Header<'_> {
    fn guard(&self) -> &Ident {
        &self.guard
    }

    fn body(&self) -> Result<Vec<c::Tokens>, Error> {
        let includes = quote! {
            #include <net/genetlink.h>
            #include <net/netlink.h>

            #include <$(self.include)>
        };

        let binary = self.binary.as_ref().map(|x| {
            quote! {
                struct $x {
                    const void *data;
                    u16 len;
                };
            }
        });

        [Ok(includes)]
            .into_iter()
            .chain(binary.map(Ok))
            .chain(self.records.iter().map(Part::render))
            .collect()
    }
}

struct Replied<'s> {
    op: &'s str,
    tag: Ident,
    set: &'s Set<'s, Strict>,
    attributes: Vec<&'s Attr<'s, Strict>>,
}

struct Tree<'s> {
    operations: Vec<Replied<'s>>,
    sent: Vec<Sent<String>>,
    nested: OrderMap<&'s str, nest::Nest<'s>>,
}

impl<'s> Tree<'s> {
    fn new(x: &'s Family<'s>, plans: &[Plan<'s>]) -> Result<Self, Error> {
        let mut operations = vec![];
        let mut seen = BTreeSet::new();

        for plan in plans {
            let spec = plan.op.spec;

            for target in plan.sent.iter().filter_map(Sent::target) {
                if !seen.insert(target.tag.to_string()) {
                    continue;
                }

                let name = spec.attribute_set.as_ref().ok_or_else(|| {
                    unsupported(
                        Place::Operation(spec.name.clone()),
                        "a reply with no `attribute-set`",
                    )
                })?;

                let set = x.set(name)?;

                let attributes = target
                    .attributes
                    .iter()
                    .map(|a| {
                        set.attribute(a).ok_or_else(|| Error::Reference {
                            place: Place::Operation(spec.name.clone()).to_string(),
                            kind: "attribute",
                            name: a.clone(),
                        })
                    })
                    .collect::<Result<Vec<_>, Error>>()?;

                operations.push(Replied {
                    op: &spec.name,
                    tag: target.tag.clone(),
                    set,
                    attributes,
                });
            }
        }

        let roots = operations
            .iter()
            .flat_map(|o| o.attributes.iter().filter_map(|a| nest::nested(o.set, a)))
            .collect::<Vec<_>>();

        let sent = plans
            .iter()
            .flat_map(|x| &x.sent)
            .map(|x| x.as_ref().map(|x| x.tag.to_string()))
            .collect();

        Ok(Self {
            nested: nest::sets(x, roots)?,
            operations,
            sent,
        })
    }

    fn has(&self, owner: &str, attribute: &str) -> bool {
        let operation = self.operations.iter().any(|o| {
            (o.op == owner || o.set.spec.name == owner)
                && o.attributes.iter().any(|a| a.spec.name == attribute)
        });

        operation
            || self
                .nested
                .get(owner)
                .is_some_and(|n| n.set.attribute(attribute).is_some())
    }

    fn records(&self, x: &Family<'_>, settings: &Settings<'_>) -> Result<Vec<Part>, Error> {
        let operations = self
            .operations
            .iter()
            .map(|o| {
                let tag = o.tag.to_string();

                let fills = self
                    .sent
                    .iter()
                    .filter(|x| x.target() == Some(&tag))
                    .map(|x| x.fill(settings.fill(o.op)))
                    .collect();

                Record::operation(
                    x,
                    settings,
                    (o.op, o.tag.clone()),
                    (o.set, fills),
                    o.attributes.iter().copied(),
                )
            })
            .collect::<Result<Vec<_>, Error>>()?;

        let nested = self
            .nested
            .iter()
            .map(|(name, nest)| {
                let tag = Ident::new(Place::Set((*name).to_owned()), stem(x, name))?;

                Record::nested(x, settings, tag, nest.set)
            })
            .collect::<Result<Vec<_>, Error>>()?;

        let used = nested
            .iter()
            .chain(&operations)
            .flat_map(Record::nests)
            .collect::<BTreeSet<_>>();

        Ok(nested
            .into_iter()
            .chain(operations)
            .map(|x| x.part(&used))
            .collect())
    }
}

pub(crate) fn tags<'s>(x: &'s Family<'s>) -> Result<Vec<Ident>, Error> {
    let tree = Tree::new(x, &plans(x)?)?;

    tree.nested
        .keys()
        .map(|name| Ident::new(Place::Set((*name).to_owned()), stem(x, name)))
        .chain(tree.operations.iter().map(|o| Ok(o.tag.clone())))
        .collect()
}

pub(crate) fn render(
    x: &Family<'_>,
    include: &Include,
    settings: &[(String, Setting)],
) -> Result<String, Error> {
    let plans = plans(x)?;
    let tree = Tree::new(x, &plans)?;
    let settings = Settings::new(x, settings, |owner, attribute| tree.has(owner, attribute))?;
    let uapi = uapi::header(x, false)?;
    let records = tree.records(x, &settings)?;

    if records.is_empty() {
        return Err(unsupported(
            Place::Operations,
            "a reply header with no reply attributes",
        ));
    }

    let binary = records
        .iter()
        .flat_map(Part::fields)
        .find_map(|x| x.binary().cloned());

    unique(
        uapi.tags()
            .chain(binary.clone())
            .chain(records.iter().flat_map(Part::tags)),
    )?;

    x.file(&Header {
        include,
        guard: Family::guard(Place::ReplyGuard, format!("{}_NL_REPLY_H", x.upper()))?,
        taken: uapi.names().collect(),
        binary,
        records,
    })
}
