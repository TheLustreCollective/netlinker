mod limit;
pub(crate) mod nla;

use crate::{
    Error,
    family::{self, Bounds, Family, Mode, first_present, flags, lower, unsupported, upper},
    nest::{self, Nest, Shape},
    place::Place,
    print::{CLOSE, OPEN},
    text::{Ident, Include, Names},
    uapi,
};
use genco::{lang::c, prelude::*};
use limit::{End, Int, Limit};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrSet, AttrType, Checks, DefinitionType, Literal, Strict, SubOperation},
};
use nla::{Nla, scalar};
use ordermap::OrderMap;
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
    pub(crate) min: Bound,
    pub(crate) max: Bound,
}

impl Record {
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
                .min = $(&self.min),
                .max = $(&self.max),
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

pub(crate) struct Policy {
    pub(crate) name: Ident,
    comment: Option<(Ident, Mode)>,
    max: Ident,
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

const UNSIGNED: Bounds = Bounds {
    min: 0,
    max: i16::MAX as i128,
};

const SHORT: Bounds = Bounds {
    min: i16::MIN as i128,
    max: i16::MAX as i128,
};

struct Check<'a> {
    family: &'a Family<'a>,
    set: &'a AttrSet<Strict>,
    attribute: &'a str,
    place: Place,
}

impl Check<'_> {
    fn misplaced(&self, check: &'static str) -> Error {
        Error::Check {
            place: self.place.to_string(),
            check,
        }
    }

    fn forbid(&self, checks: &[(&'static str, bool)]) -> Result<(), Error> {
        first_present(checks, |check| self.misplaced(check))
    }

    fn literal(
        &self,
        what: &'static str,
        x: &Literal,
        bounds: &Bounds,
    ) -> Result<(i128, Bound), Error> {
        let (value, bound) = match x {
            Literal::Int(i64::MIN) => (
                i64::MIN,
                Bound::Limit(Limit {
                    int: Int::S64,
                    end: End::Min,
                }),
            ),
            Literal::Int(v) => (*v, Bound::Int(*v)),
            Literal::Name(name) => (
                self.constant(name)?,
                Bound::Name(Ident::new(
                    self.place.clone(),
                    format!("{}_{}", self.family.upper(), upper(name)),
                )?),
            ),
        };

        Ok((bounds.check(self.place.clone(), what, value)?.into(), bound))
    }

    fn bound(
        &self,
        what: &'static str,
        x: &Literal,
        bounds: &Bounds,
    ) -> Result<(i128, Bound), Error> {
        let limit = match x {
            Literal::Name(name) if self.family.resolved.definition(name).is_none() => {
                Limit::named(name)
            }
            _ => None,
        };

        match limit {
            Some(limit) => Ok((
                bounds.check(self.place.clone(), what, limit.value())?,
                Bound::Limit(limit),
            )),
            None => self.literal(what, x, bounds),
        }
    }

    fn record(&self) -> Result<Ident, Error> {
        let constant = self
            .family
            .prefix(self.set)
            .name(self.place.clone(), self.attribute)?;

        Ident::new(
            Place::Range(Box::new(self.place.clone())),
            format!("{}_range", constant.to_string().to_lowercase()),
        )
    }

    fn constant(&self, name: &str) -> Result<i64, Error> {
        match self.family.resolved.definition(name) {
            Some(d) if d.r#type == DefinitionType::Const => match d.value {
                Some(Literal::Int(v)) => Some(v),
                _ => None,
            },
            _ => None,
        }
        .ok_or_else(|| Error::Reference {
            place: self.place.to_string(),
            kind: "integer constant",
            name: name.to_owned(),
        })
    }

    fn mask(&self, name: &str) -> Result<i64, Error> {
        match self.family.resolved.definition(name) {
            Some(d) if d.r#type == DefinitionType::Flags => {
                Ok(flags(d)?.iter().fold(0, |mask, (_, bit)| mask | bit))
            }
            _ => Err(Error::Reference {
                place: self.place.to_string(),
                kind: "flags definition",
                name: name.to_owned(),
            }),
        }
    }

    fn integer(&self, nla: Nla, int: Int, checks: &Checks) -> Result<Rule, Error> {
        self.forbid(&[
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
            ("flags-mask", nla.signed() && checks.flags_mask.is_some()),
        ])?;

        let bounds = int.bounds();

        let min = checks
            .min
            .as_ref()
            .map(|x| self.bound("min", x, &bounds))
            .transpose()?;

        let max = checks
            .max
            .as_ref()
            .map(|x| self.bound("max", x, &bounds))
            .transpose()?;

        if let (Some((low, _)), Some((high, _))) = (&min, &max) {
            Bounds {
                min: bounds.min,
                max: *high,
            }
            .check(self.place.clone(), "min", *low)?;
        }

        let short = [&min, &max]
            .into_iter()
            .flatten()
            .all(|(x, _)| SHORT.contains(*x));

        let limit = |end| Bound::Limit(Limit { int, end });

        match (
            &checks.flags_mask,
            min.map(|(_, x)| x),
            max.map(|(_, x)| x),
            short,
        ) {
            (Some(name), None, None, _) => Ok(Rule::Mask(nla, self.mask(name)?)),
            (Some(_), _, _, _) => Err(unsupported(
                self.place.clone(),
                "`flags-mask` with `min` or `max`",
            )),
            (None, None, None, _) => Ok(Rule::Plain(nla)),
            (None, Some(min), None, true) => Ok(Rule::Min(nla, min)),
            (None, None, Some(max), true) => Ok(Rule::Max(nla, max)),
            (None, Some(min), Some(max), true) => Ok(Rule::Range(nla, min, max)),
            (None, min, max, false) => Ok(Rule::Full(Record {
                nla,
                name: self.record()?,
                min: min.unwrap_or_else(|| limit(End::Min)),
                max: max.unwrap_or_else(|| limit(End::Max)),
            })),
        }
    }

    fn length(&self, what: &'static str, x: Option<&Literal>) -> Result<Option<Bound>, Error> {
        x.map(|x| self.literal(what, x, &UNSIGNED).map(|(_, bound)| bound))
            .transpose()
    }

    fn string(&self, checks: &Checks) -> Result<Rule, Error> {
        self.forbid(&[
            ("min", checks.min.is_some()),
            ("max", checks.max.is_some()),
            ("flags-mask", checks.flags_mask.is_some()),
            ("min-len", checks.min_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
        ])?;

        Ok(match self.length("max-len", checks.max_len.as_ref())? {
            Some(len) => Rule::Len(Nla::NulString, len),
            None => Rule::Plain(Nla::NulString),
        })
    }

    fn binary(&self, checks: &Checks) -> Result<Rule, Error> {
        self.forbid(&[
            ("min", checks.min.is_some()),
            ("max", checks.max.is_some()),
            ("flags-mask", checks.flags_mask.is_some()),
        ])?;

        let exact = self.length("exact-len", checks.exact_len.as_ref())?;
        let min = self.length("min-len", checks.min_len.as_ref())?;
        let max = self.length("max-len", checks.max_len.as_ref())?;

        match (exact, min, max) {
            (Some(len), None, None) => Ok(Rule::ExactLen(len)),
            (Some(_), _, _) => Err(unsupported(
                self.place.clone(),
                "`exact-len` with `min-len` or `max-len`",
            )),
            (None, None, None) => Ok(Rule::Plain(Nla::Binary)),
            (None, None, Some(max)) => Ok(Rule::Len(Nla::Binary, max)),
            (None, Some(min), None) => Ok(Rule::MinLen(min)),
            (None, Some(min), Some(max)) => Ok(Rule::Range(Nla::Binary, min, max)),
        }
    }

    fn any(&self, checks: &Checks) -> Result<(), Error> {
        self.forbid(&[
            ("min", checks.min.is_some()),
            ("max", checks.max.is_some()),
            ("flags-mask", checks.flags_mask.is_some()),
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
        ])
    }
}

const NO_CHECKS: Checks = Checks {
    flags_mask: None,
    min: None,
    max: None,
    min_len: None,
    max_len: None,
    exact_len: None,
    unterminated_ok: None,
};

fn nested_name(x: &Family<'_>, set: &str) -> Result<Ident, Error> {
    Ident::new(
        Place::Policy(Box::new(Place::Set(set.to_owned()))),
        format!("{}_{}_nl_policy", lower(&x.spec().name), lower(set)),
    )
}

pub(crate) fn entry(
    x: &Family<'_>,
    set: &Set<'_, Strict>,
    a: &Attr<'_, Strict>,
) -> Result<Option<Rule>, Error> {
    let check = Check {
        family: x,
        set: set.spec,
        attribute: &a.spec.name,
        place: Place::Attribute(set.spec.name.clone(), a.spec.name.clone()),
    };

    let shape = Shape::new(a).ok_or_else(|| Error::NoType {
        place: check.place.to_string(),
    })?;

    let checks = a.property(|x| x.checks.as_ref()).unwrap_or(&NO_CHECKS);
    let order = a.property(|x| x.byte_order.as_ref()).copied();

    let policy = match shape {
        Shape::Filler => return Ok(None),
        Shape::Nest(nested) => {
            check.any(checks)?;

            match nested {
                Some(nested) => Rule::Nested(nested_name(x, nested)?),
                None => Rule::Plain(Nla::Nested),
            }
        }
        Shape::Other(AttrType::Flag) => {
            check.any(checks)?;

            Rule::Plain(Nla::Flag)
        }
        Shape::Other(AttrType::String) => check.string(checks)?,
        Shape::Other(AttrType::Binary) => check.binary(checks)?,
        Shape::Other(AttrType::IndexedArray | AttrType::NestTypeValue | AttrType::Bitfield32) => {
            return Err(unsupported(check.place, "this attribute type in a policy"));
        }
        Shape::Other(ty) => {
            let (nla, int) = scalar(ty, order)
                .ok_or_else(|| unsupported(check.place.clone(), "this `byte-order`"))?;

            check.integer(nla, int, checks)?
        }
    };

    Ok(Some(policy))
}

fn policy<'s>(
    x: &Family<'s>,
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
        if let Some(rule) = entry(x, set, a)? {
            entries.push((prefix.name(place(a), &a.spec.name)?, rule));
        }
    }

    Ok(Policy {
        name,
        comment,
        max: prefix.max(Place::Max(Box::new(Place::Set(set.spec.name.clone()))))?,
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

            out.push(Request {
                set,
                operation: &op.spec.name,
                mode: *mode,
                name: Ident::new(
                    Place::Request(*mode, op.spec.name.clone()),
                    match modes.len() {
                        1 => format!("{family}_{op_name}_nl_policy"),
                        _ => format!("{family}_{op_name}_{mode}_nl_policy"),
                    },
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

pub(crate) struct Policies(Vec<Policy>);

impl Policies {
    fn records(&self) -> Vec<&Record> {
        let mut seen = BTreeSet::new();

        self.0
            .iter()
            .flat_map(|x| &x.entries)
            .filter_map(|(_, rule)| match rule {
                Rule::Full(x) => Some(x),
                _ => None,
            })
            .filter(|x| seen.insert(x.key()))
            .collect()
    }

    pub(crate) fn render(&self) -> impl Iterator<Item = c::Tokens> {
        self.records()
            .into_iter()
            .map(Record::render)
            .chain(self.0.iter().map(Policy::render))
    }
}

impl Names for Policies {
    fn names(&self) -> impl Iterator<Item = Ident> {
        self.records()
            .into_iter()
            .map(|x| x.name.clone())
            .chain(self.0.iter().flat_map(Names::names))
    }
}

pub(crate) fn policies(x: &Family<'_>) -> Result<Policies, Error> {
    let requests = requests(x)?;

    let nested = requests.nested.iter().map(|(name, nest)| {
        policy(
            x,
            nest.set,
            nested_name(x, name)?,
            None,
            nest.set.attributes().collect(),
        )
    });

    let ops = requests.operations.iter().map(|r| {
        policy(
            x,
            r.set,
            r.name.clone(),
            Some((r.command.clone(), r.mode)),
            r.attributes.clone(),
        )
    });

    Ok(Policies(nested.chain(ops).collect::<Result<_, _>>()?))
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
            #include <net/netlink.h>

            #include <$(self.include)>
        };

        Ok([includes]
            .into_iter()
            .chain(self.policies.render())
            .collect())
    }
}

pub(crate) fn render(x: &Family<'_>, include: &Include) -> Result<String, Error> {
    let policies = policies(x)?;

    x.file(&Header {
        include,
        guard: Family::guard(Place::PolicyGuard, format!("{}_NL_POLICY_H", x.upper()))?,
        policies,
    })
}
