mod entry;
mod limit;
pub(crate) mod nla;
mod reader;

use crate::{
    Error,
    family::{self, Family, Mode, lower, unsupported},
    nest::{self, Nest, Shape},
    place::Place,
    print::{CLOSE, OPEN},
    reply,
    text::{Ident, Include, Names, unique},
    uapi,
};
pub(crate) use entry::{Side, entry};
use genco::{lang::c, prelude::*};
use limit::Limit;
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{Strict, SubOperation},
};
use nla::Nla;
use ordermap::OrderMap;
use reader::{Reader, Readers, Shared, Source};
use std::collections::BTreeSet;

pub(crate) enum Bound {
    Int(i64),
    Name(Ident),
    Limit(Limit),
}

impl Bound {
    fn text(&self, limit: fn(Limit) -> String) -> String {
        match self {
            Self::Int(x) => x.to_string(),
            Self::Name(x) => x.to_string(),
            Self::Limit(x) => limit(*x),
        }
    }

    fn kernel(&self) -> String {
        self.text(Limit::kernel)
    }

    pub(crate) fn user(&self) -> String {
        self.text(Limit::user)
    }
}

impl FormatInto<C> for &Bound {
    fn format_into(self, tokens: &mut c::Tokens) {
        tokens.append(self.kernel());
    }
}

pub(crate) struct Record {
    nla: Nla,
    name: Ident,
    min: Bound,
    max: Bound,
}

impl Record {
    const fn suffix(&self) -> &'static str {
        match self.nla.signed() {
            true => "LL",
            false => "ULL",
        }
    }

    fn text(&self, bound: &Bound, limit: fn(Limit) -> String) -> String {
        match bound {
            Bound::Int(x) => format!("{x}{}", self.suffix()),
            _ => bound.text(limit),
        }
    }

    pub(crate) fn user(&self) -> [String; 2] {
        [&self.min, &self.max].map(|x| self.text(x, Limit::user))
    }

    const fn kind(&self) -> &'static str {
        match self.nla.signed() {
            true => "netlink_range_validation_signed",
            false => "netlink_range_validation",
        }
    }

    const fn macro_name(&self) -> &'static str {
        match self.nla.signed() {
            true => "NLA_POLICY_FULL_RANGE_SIGNED",
            false => "NLA_POLICY_FULL_RANGE",
        }
    }

    fn key(&self) -> String {
        format!(
            "{} {} {} {}",
            self.nla,
            self.name,
            self.min.kernel(),
            self.max.kernel()
        )
    }

    fn render(&self) -> c::Tokens {
        quote! {
            static const struct $(self.kind()) $(&self.name) = {
                .min = $(self.text(&self.min, Limit::kernel)),
                .max = $(self.text(&self.max, Limit::kernel)),
            };
        }
    }
}

pub(crate) enum Rule {
    Plain(Nla),
    Len(Nla, Bound),
    Nested(Ident),
    Mask(Nla, i64),
    Min(Nla, Bound),
    Max(Nla, Bound),
    Range(Nla, Bound, Bound),
    Full(Record),
    MinLen(Bound),
    ExactLen(Bound),
}

impl FormatInto<C> for &Rule {
    fn format_into(self, tokens: &mut c::Tokens) {
        quote_in! { *tokens =>
            $(match self {
                Rule::Plain(nla) => { { .type = $(*nla), } }
                Rule::Len(nla, len) => { { .type = $(*nla), .len = $len, } }
                Rule::Nested(set) => { NLA_POLICY_NESTED($set) }
                Rule::Mask(nla, mask) => { NLA_POLICY_MASK($(*nla), $(format_args!("{mask:#x}"))) }
                Rule::Min(nla, min) => { NLA_POLICY_MIN($(*nla), $min) }
                Rule::Max(nla, max) => { NLA_POLICY_MAX($(*nla), $max) }
                Rule::Range(nla, min, max) => { NLA_POLICY_RANGE($(*nla), $min, $max) }
                Rule::Full(record) => { $(record.macro_name())($(record.nla), &$(&record.name)) }
                Rule::MinLen(len) => { NLA_POLICY_MIN_LEN($len) }
                Rule::ExactLen(len) => { NLA_POLICY_EXACT_LEN($len) }
            })
        }
    }
}

impl Rule {
    pub(crate) const fn nla(&self) -> Nla {
        match self {
            Self::Plain(x)
            | Self::Len(x, _)
            | Self::Mask(x, _)
            | Self::Min(x, _)
            | Self::Max(x, _)
            | Self::Range(x, _, _) => *x,
            Self::Full(x) => x.nla,
            Self::Nested(_) => Nla::Nested,
            Self::MinLen(_) | Self::ExactLen(_) => Nla::Binary,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Size {
    Set,
    Request,
}

pub(crate) struct Policy {
    pub(crate) name: Ident,
    comment: Option<(Ident, Mode)>,
    max: Ident,
    pub(crate) maxattr: Ident,
    entries: Vec<(Ident, Rule)>,
}

impl Names for Policy {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}

impl Policy {
    pub(crate) fn render(&self) -> c::Tokens {
        quote! {
            $(if let Some((command, mode)) = &self.comment => $OPEN $command - $(mode.key()) $CLOSE)
            static const struct nla_policy $(&self.name)[$(&self.max) + 1] = {
                $(for (attribute, rule) in &self.entries join ($['\r']) => [$attribute] = $rule,)
            };
        }
    }
}

fn nested_name(x: &Family<'_>, set: &str) -> Result<Ident, Error> {
    Ident::new(
        Place::Policy(Box::new(Place::Set(set.to_owned()))),
        format!("{}_{}_nl_policy", lower(&x.spec().name), lower(set)),
    )
}

fn policy<'s>(
    x: &Family<'s>,
    size: Size,
    set: &Set<'s, Strict>,
    name: Ident,
    comment: Option<(Ident, Mode)>,
    attributes: Vec<&Attr<'s, Strict>>,
) -> Result<Policy, Error> {
    let prefix = x.prefix(set.spec);
    let place = |a: &Attr<'s, Strict>| Place::Attribute(set.spec.name.clone(), a.spec.name.clone());

    let mut attributes = attributes;

    attributes.sort_by_key(|a| a.value);

    let mut entries = vec![];

    for a in attributes {
        if let Some(rule) = entry(x, set, a, Side::Request)? {
            entries.push((prefix.name(place(a), &a.spec.name)?, rule));
        }
    }

    let whole = prefix.max(Place::Max(Box::new(Place::Set(set.spec.name.clone()))))?;

    let maxattr = match (&comment, entries.last()) {
        (Some(_), Some((last, _))) => last.clone(),
        _ => whole.clone(),
    };

    let max = match size {
        Size::Request => maxattr.clone(),
        Size::Set => whole,
    };

    Ok(Policy {
        name,
        comment,
        max,
        maxattr,
        entries,
    })
}

fn repeated(place: Place, mode: Mode, names: &[String]) -> Result<(), Error> {
    let mut seen = BTreeSet::new();

    match names.iter().find(|x| !seen.insert(x.as_str())) {
        Some(x) => Err(Error::Repeated {
            place: place.to_string(),
            mode,
            attribute: x.clone(),
        }),
        None => Ok(()),
    }
}

fn filler(attributes: &[&Attr<'_, Strict>]) -> bool {
    attributes
        .iter()
        .all(|a| matches!(Shape::new(a), Some(Shape::Filler)))
}

pub(crate) struct Request<'s> {
    pub(crate) set: &'s Set<'s, Strict>,
    pub(crate) operation: &'s str,
    pub(crate) mode: Mode,
    name: Ident,
    reader: Ident,
    command: Ident,
    pub(crate) attributes: Vec<&'s Attr<'s, Strict>>,
}

pub(crate) struct Requests<'s> {
    pub(crate) operations: Vec<Request<'s>>,
    pub(crate) nested: OrderMap<&'s str, Nest<'s>>,
}

fn operations<'s>(x: &'s Family<'s>) -> Result<Vec<Request<'s>>, Error> {
    let family = lower(&x.spec().name);
    let commands = x.commands();

    let mut out = vec![];

    for op in x.resolved.operations() {
        let modes: Vec<(Mode, &Vec<String>)> =
            [(Mode::Do, &op.spec.r#do), (Mode::Dump, &op.spec.dump)]
                .into_iter()
                .filter_map(|(mode, x): (_, &Option<SubOperation>)| {
                    let names = x.as_ref()?.request.as_ref()?.attributes.as_ref()?;

                    (!names.is_empty()).then_some((mode, names))
                })
                .collect();

        let place = || Place::Operation(op.spec.name.clone());

        for (mode, names) in &modes {
            let set_name = op
                .spec
                .attribute_set
                .as_ref()
                .ok_or_else(|| unsupported(place(), "a request with no `attribute-set`"))?;

            let set = x.set(set_name)?;

            repeated(place(), *mode, names)?;

            let attributes = names
                .iter()
                .map(|name| {
                    set.attribute(name).ok_or_else(|| Error::Reference {
                        place: place().to_string(),
                        kind: "attribute",
                        name: name.clone(),
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?;

            if filler(&attributes) {
                return Err(Error::Filler {
                    place: place().to_string(),
                    mode: *mode,
                });
            }

            let op_name = lower(&op.spec.name);
            let request = || Place::Request(*mode, op.spec.name.clone());

            let suffix = match modes.len() {
                1 => String::new(),
                _ => format!("_{mode}"),
            };

            out.push(Request {
                set,
                operation: &op.spec.name,
                mode: *mode,
                name: Ident::new(request(), format!("{family}_{op_name}{suffix}_nl_policy"))?,
                reader: Ident::new(
                    Place::Reader(Box::new(request())),
                    format!("{family}_nl_{op_name}{suffix}_req"),
                )?,
                command: commands.name(place(), &op.spec.name)?,
                attributes,
            });
        }
    }

    Ok(out)
}

pub(crate) fn requests<'s>(x: &'s Family<'s>) -> Result<Requests<'s>, Error> {
    uapi::enums(x)?;

    let operations = operations(x)?;

    let nested = nest::sets(
        x,
        operations
            .iter()
            .flat_map(|r| r.attributes.iter().filter_map(|a| nest::nested(r.set, a))),
    )?;

    for (name, nest) in &nested {
        if filler(&nest.set.attributes().collect::<Vec<_>>()) {
            return Err(Error::EmptyNest {
                attribute: nest.attribute.clone(),
                set: (*name).to_owned(),
            });
        }
    }

    Ok(Requests { operations, nested })
}

pub(crate) struct Policies {
    policies: Vec<Policy>,
    readers: Readers,
    uapi: Vec<Ident>,
}

impl Policies {
    fn records(&self) -> Vec<&Record> {
        let mut seen = BTreeSet::new();

        self.policies
            .iter()
            .flat_map(|x| &x.entries)
            .filter_map(|(_, rule)| match rule {
                Rule::Full(x) => Some(x),
                _ => None,
            })
            .filter(|x| seen.insert(x.key()))
            .collect()
    }

    pub(crate) fn request(&self, command: &Ident, mode: Mode) -> Option<&Policy> {
        self.policies.iter().find(|x| {
            x.comment
                .as_ref()
                .is_some_and(|(c, m)| *m == mode && c.to_string() == command.to_string())
        })
    }

    pub(crate) fn render(&self) -> impl Iterator<Item = c::Tokens> {
        self.records()
            .into_iter()
            .map(Record::render)
            .chain(self.policies.iter().map(Policy::render))
            .chain(self.readers.render())
    }

    pub(crate) fn tags(&self, taken: Vec<Ident>) -> Result<(), Error> {
        unique(
            self.uapi
                .iter()
                .cloned()
                .chain(taken)
                .chain(self.readers.tags()),
        )
    }
}

impl Names for Policies {
    fn names(&self) -> impl Iterator<Item = Ident> {
        self.records()
            .into_iter()
            .map(|x| x.name.clone())
            .chain(self.policies.iter().flat_map(Names::names))
            .chain(self.readers.names())
    }
}

pub(crate) fn policies(x: &Family<'_>, size: Size) -> Result<Policies, Error> {
    let requests = requests(x)?;
    let shared = Shared::new(x)?;

    let mut policies = vec![];
    let mut readers = vec![];

    for (name, nest) in &requests.nested {
        let attributes: Vec<_> = nest.set.attributes().collect();
        let tag = Ident::new(
            Place::Reader(Box::new(Place::Set((*name).to_owned()))),
            format!("{}_req", reply::stem(x, name)),
        )?;

        let policy = policy(
            x,
            size,
            nest.set,
            nested_name(x, name)?,
            None,
            attributes.clone(),
        )?;

        readers.push(Reader::new(
            x,
            (tag, Source::Nest),
            (&policy, nest.set),
            &attributes,
            &shared,
        )?);

        policies.push(policy);
    }

    for r in &requests.operations {
        let policy = policy(
            x,
            size,
            r.set,
            r.name.clone(),
            Some((r.command.clone(), r.mode)),
            r.attributes.clone(),
        )?;

        readers.push(Reader::new(
            x,
            (r.reader.clone(), Source::Message),
            (&policy, r.set),
            &r.attributes,
            &shared,
        )?);

        policies.push(policy);
    }

    Ok(Policies {
        policies,
        readers: Readers::new(shared, readers),
        uapi: match uapi::header(x, false) {
            Ok(header) => header.tags().collect(),
            Err(_) => vec![],
        },
    })
}

pub(crate) struct Header<'x> {
    include: &'x Include,
    guard: Ident,
    policies: Policies,
}

impl Names for Header<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.policies.names())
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

        self.policies.tags(vec![])?;

        Ok([includes]
            .into_iter()
            .chain(self.policies.render())
            .collect())
    }
}

pub(crate) fn render(x: &Family<'_>, include: &Include) -> Result<String, Error> {
    let policies = policies(x, Size::Set)?;

    x.file(&Header {
        include,
        guard: Family::guard(Place::PolicyGuard, format!("{}_NL_POLICY_H", x.upper()))?,
        policies,
    })
}
