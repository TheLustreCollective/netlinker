use crate::{
    Error,
    family::{Bounds, Family, Mode, first_present, flags, lower, unsupported, upper},
    nest::{self, Shape},
    place::Place,
    print::{CLOSE, OPEN},
    text::{Ident, Names, unique},
    uapi,
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, ByteOrder, Checks, DefinitionType, Literal, Strict, SubOperation},
};
use std::{collections::BTreeSet, fmt};

enum Bound {
    Int(i64),
    Name(Ident),
}

impl FormatInto<C> for &Bound {
    fn format_into(self, tokens: &mut c::Tokens) {
        match self {
            Bound::Int(x) => tokens.append(*x),
            Bound::Name(x) => tokens.append(x),
        }
    }
}

#[derive(Clone, Copy)]
enum Nla {
    Be16,
    Be32,
    U8,
    U16,
    U32,
    U64,
    Uint,
    S8,
    S16,
    S32,
    S64,
    Sint,
    NulString,
    Binary,
    Flag,
    Nested,
}

impl Nla {
    const fn signed(self) -> bool {
        matches!(
            self,
            Self::S8 | Self::S16 | Self::S32 | Self::S64 | Self::Sint
        )
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Be16 => "NLA_BE16",
            Self::Be32 => "NLA_BE32",
            Self::U8 => "NLA_U8",
            Self::U16 => "NLA_U16",
            Self::U32 => "NLA_U32",
            Self::U64 => "NLA_U64",
            Self::Uint => "NLA_UINT",
            Self::S8 => "NLA_S8",
            Self::S16 => "NLA_S16",
            Self::S32 => "NLA_S32",
            Self::S64 => "NLA_S64",
            Self::Sint => "NLA_SINT",
            Self::NulString => "NLA_NUL_STRING",
            Self::Binary => "NLA_BINARY",
            Self::Flag => "NLA_FLAG",
            Self::Nested => "NLA_NESTED",
        }
    }
}

impl fmt::Display for Nla {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FormatInto<C> for Nla {
    fn format_into(self, tokens: &mut c::Tokens) {
        tokens.append(self.to_string());
    }
}

enum Rule {
    Plain(Nla),
    Len(Nla, Bound),
    Nested(Ident),
    Mask(Nla, i64),
    Min(Nla, Bound),
    Max(Nla, Bound),
    Range(Nla, Bound, Bound),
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
                Rule::MinLen(len) => { NLA_POLICY_MIN_LEN($len) }
                Rule::ExactLen(len) => { NLA_POLICY_EXACT_LEN($len) }
            })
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
    max: i16::MAX as i64,
};

const SIGNED: Bounds = Bounds {
    min: i16::MIN as i64,
    max: i16::MAX as i64,
};

struct Check<'a> {
    family: &'a Family<'a>,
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

    fn literal(&self, what: &'static str, x: &Literal, bounds: &Bounds) -> Result<Bound, Error> {
        let (value, bound) = match x {
            Literal::Int(v) => (*v, Bound::Int(*v)),
            Literal::Name(name) => (
                self.constant(name)?,
                Bound::Name(Ident::new(
                    self.place.clone(),
                    format!("{}_{}", self.family.upper(), upper(name)),
                )?),
            ),
        };

        bounds.check(self.place.clone(), what, value)?;

        Ok(bound)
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

    fn integer(&self, nla: Nla, checks: &Checks) -> Result<Rule, Error> {
        self.forbid(&[
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
            ("flags-mask", nla.signed() && checks.flags_mask.is_some()),
        ])?;

        let bounds = match nla.signed() {
            true => &SIGNED,
            false => &UNSIGNED,
        };

        let min = checks
            .min
            .as_ref()
            .map(|x| self.literal("min", x, bounds))
            .transpose()?;

        let max = checks
            .max
            .as_ref()
            .map(|x| self.literal("max", x, bounds))
            .transpose()?;

        match (&checks.flags_mask, min, max) {
            (Some(name), None, None) => Ok(Rule::Mask(nla, self.mask(name)?)),
            (Some(_), _, _) => Err(unsupported(
                self.place.clone(),
                "`flags-mask` with `min` or `max`",
            )),
            (None, None, None) => Ok(Rule::Plain(nla)),
            (None, Some(min), None) => Ok(Rule::Min(nla, min)),
            (None, None, Some(max)) => Ok(Rule::Max(nla, max)),
            (None, Some(min), Some(max)) => Ok(Rule::Range(nla, min, max)),
        }
    }

    fn length(&self, what: &'static str, x: Option<&Literal>) -> Result<Option<Bound>, Error> {
        x.map(|x| self.literal(what, x, &UNSIGNED)).transpose()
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

const fn scalar(x: AttrType, order: Option<ByteOrder>) -> Option<Nla> {
    match (x, order) {
        (AttrType::U16, Some(ByteOrder::BigEndian)) => Some(Nla::Be16),
        (AttrType::U32, Some(ByteOrder::BigEndian)) => Some(Nla::Be32),
        (_, Some(_)) => None,
        (AttrType::U8, None) => Some(Nla::U8),
        (AttrType::U16, None) => Some(Nla::U16),
        (AttrType::U32, None) => Some(Nla::U32),
        (AttrType::U64, None) => Some(Nla::U64),
        (AttrType::Uint, None) => Some(Nla::Uint),
        (AttrType::S8, None) => Some(Nla::S8),
        (AttrType::S16, None) => Some(Nla::S16),
        (AttrType::S32, None) => Some(Nla::S32),
        (AttrType::S64, None) => Some(Nla::S64),
        (AttrType::Sint, None) => Some(Nla::Sint),
        (_, None) => None,
    }
}

fn nested_name(x: &Family<'_>, set: &str) -> Result<Ident, Error> {
    Ident::new(
        Place::Policy(Box::new(Place::Set(set.to_owned()))),
        format!("{}_{}_nl_policy", lower(&x.spec().name), lower(set)),
    )
}

fn entry(x: &Family<'_>, set: &str, a: &Attr<'_, Strict>) -> Result<Option<Rule>, Error> {
    let check = Check {
        family: x,
        place: Place::Attribute(set.to_owned(), a.spec.name.clone()),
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
            let nla = scalar(ty, order)
                .ok_or_else(|| unsupported(check.place.clone(), "this `byte-order`"))?;

            check.integer(nla, checks)?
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
        if let Some(rule) = entry(x, &set.spec.name, a)? {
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

struct Request<'s> {
    set: &'s Set<'s, Strict>,
    name: Ident,
    comment: (Ident, Mode),
    attributes: Vec<&'s Attr<'s, Strict>>,
}

fn requests<'s>(x: &'s Family<'s>) -> Result<Vec<Request<'s>>, Error> {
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
                name: Ident::new(
                    Place::Request(*mode, op.spec.name.clone()),
                    match modes.len() {
                        1 => format!("{family}_{op_name}_nl_policy"),
                        _ => format!("{family}_{op_name}_{mode}_nl_policy"),
                    },
                )?,
                comment: (commands.name(place(), &op.spec.name)?, *mode),
                attributes,
            });
        }
    }

    Ok(out)
}

pub(crate) fn policies(x: &Family<'_>) -> Result<Vec<Policy>, Error> {
    uapi::enums(x)?;

    let requests = requests(x)?;

    let sets = nest::sets(
        x,
        requests
            .iter()
            .flat_map(|r| r.attributes.iter().filter_map(|a| nest::nested(r.set, a))),
    )?;

    let nested = sets.iter().map(|(name, nest)| {
        let attributes: Vec<_> = nest.set.attributes().collect();

        if filler(&attributes) {
            return Err(Error::EmptyNest {
                attribute: nest.attribute.clone(),
                set: (*name).to_owned(),
            });
        }

        policy(x, nest.set, nested_name(x, name)?, None, attributes)
    });

    let ops = requests.iter().map(|r| {
        policy(
            x,
            r.set,
            r.name.clone(),
            Some(r.comment.clone()),
            r.attributes.clone(),
        )
    });

    nested.chain(ops).collect()
}

pub(crate) fn render(x: &Family<'_>) -> Result<String, Error> {
    let policies = policies(x)?;

    let guard = Ident::new(Place::PolicyGuard, format!("{}_NL_POLICY_H", x.upper()))?
        .behind(Place::PolicyGuard, "_");

    unique(
        [guard.clone()]
            .into_iter()
            .chain(policies.iter().flat_map(Names::names)),
    )?;

    let includes = quote! {
        #include <net/netlink.h>

        #include <$(&x.header)>
    };

    x.file(
        &guard,
        [includes]
            .into_iter()
            .chain(policies.iter().map(Policy::render)),
    )
}
