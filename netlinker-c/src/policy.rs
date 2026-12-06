use crate::{
    Error,
    family::{Family, flags, lower, unsupported, upper},
    text::{Ident, unique},
};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, ByteOrder, Checks, DefinitionType, Literal, Strict, SubOperation},
};
use ordermap::{OrderMap, ordermap};
use std::collections::BTreeSet;

enum Bound {
    Int(i64),
    Name(Ident),
}

impl Bound {
    fn text(&self) -> String {
        match self {
            Self::Int(x) => x.to_string(),
            Self::Name(x) => x.to_string(),
        }
    }
}

enum Rule {
    Plain(&'static str),
    Len(&'static str, Bound),
    Nested(Ident),
    Mask(&'static str, i64),
    Min(&'static str, Bound),
    Max(&'static str, Bound),
    Range(&'static str, Bound, Bound),
    MinLen(Bound),
    ExactLen(Bound),
}

impl Rule {
    fn text(&self) -> String {
        match self {
            Self::Plain(nla) => format!("{{ .type = {nla}, }}"),
            Self::Len(nla, len) => format!("{{ .type = {nla}, .len = {}, }}", len.text()),
            Self::Nested(set) => format!("NLA_POLICY_NESTED({set})"),
            Self::Mask(nla, mask) => format!("NLA_POLICY_MASK({nla}, {mask:#x})"),
            Self::Min(nla, min) => format!("NLA_POLICY_MIN({nla}, {})", min.text()),
            Self::Max(nla, max) => format!("NLA_POLICY_MAX({nla}, {})", max.text()),
            Self::Range(nla, min, max) => {
                format!("NLA_POLICY_RANGE({nla}, {}, {})", min.text(), max.text())
            }
            Self::MinLen(len) => format!("NLA_POLICY_MIN_LEN({})", len.text()),
            Self::ExactLen(len) => format!("NLA_POLICY_EXACT_LEN({})", len.text()),
        }
    }
}

pub(crate) struct Policy {
    pub(crate) name: Ident,
    comment: Option<(Ident, &'static str)>,
    max: Ident,
    entries: Vec<(Ident, Rule)>,
}

impl Policy {
    pub(crate) fn render(&self) -> Vec<String> {
        self.comment
            .iter()
            .map(|(command, mode)| format!("/* {command} - {mode} */"))
            .chain([format!(
                "static const struct nla_policy {}[{} + 1] = {{",
                self.name, self.max
            )])
            .chain(
                self.entries
                    .iter()
                    .map(|(attribute, rule)| format!("\t[{attribute}] = {},", rule.text())),
            )
            .chain(["};".to_owned()])
            .collect()
    }
}

struct Bounds {
    min: i64,
    max: i64,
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
    place: String,
}

impl Check<'_> {
    fn misplaced(&self, check: &'static str) -> Error {
        Error::Check {
            place: self.place.clone(),
            check,
        }
    }

    fn forbid(&self, checks: &[(&'static str, bool)]) -> Result<(), Error> {
        match checks.iter().find(|(_, present)| *present) {
            Some((check, _)) => Err(self.misplaced(check)),
            None => Ok(()),
        }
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

        match (bounds.min..=bounds.max).contains(&value) {
            true => Ok(bound),
            false => Err(Error::Range {
                place: self.place.clone(),
                what,
                value,
                min: bounds.min,
                max: bounds.max,
            }),
        }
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
            place: self.place.clone(),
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
                place: self.place.clone(),
                kind: "flags definition",
                name: name.to_owned(),
            }),
        }
    }

    fn integer(&self, nla: &'static str, signed: bool, checks: &Checks) -> Result<Rule, Error> {
        self.forbid(&[
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
            ("flags-mask", signed && checks.flags_mask.is_some()),
        ])?;

        let bounds = match signed {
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
            Some(len) => Rule::Len("NLA_NUL_STRING", len),
            None => Rule::Plain("NLA_NUL_STRING"),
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
            (None, None, None) => Ok(Rule::Plain("NLA_BINARY")),
            (None, None, Some(max)) => Ok(Rule::Len("NLA_BINARY", max)),
            (None, Some(min), None) => Ok(Rule::MinLen(min)),
            (None, Some(min), Some(max)) => Ok(Rule::Range("NLA_BINARY", min, max)),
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

const fn scalar(x: AttrType, order: Option<ByteOrder>) -> Option<(&'static str, bool)> {
    match (x, order) {
        (AttrType::U16, Some(ByteOrder::BigEndian)) => Some(("NLA_BE16", false)),
        (AttrType::U32, Some(ByteOrder::BigEndian)) => Some(("NLA_BE32", false)),
        (_, Some(_)) => None,
        (AttrType::U8, None) => Some(("NLA_U8", false)),
        (AttrType::U16, None) => Some(("NLA_U16", false)),
        (AttrType::U32, None) => Some(("NLA_U32", false)),
        (AttrType::U64, None) => Some(("NLA_U64", false)),
        (AttrType::Uint, None) => Some(("NLA_UINT", false)),
        (AttrType::S8, None) => Some(("NLA_S8", true)),
        (AttrType::S16, None) => Some(("NLA_S16", true)),
        (AttrType::S32, None) => Some(("NLA_S32", true)),
        (AttrType::S64, None) => Some(("NLA_S64", true)),
        (AttrType::Sint, None) => Some(("NLA_SINT", true)),
        (_, None) => None,
    }
}

fn nested_name(x: &Family<'_>, set: &str) -> Result<Ident, Error> {
    Ident::new(
        format!("the policy of attribute set `{set}`"),
        format!("{}_{}_nl_policy", lower(&x.spec().name), lower(set)),
    )
}

fn entry(x: &Family<'_>, set: &str, a: &Attr<'_, Strict>) -> Result<Option<Rule>, Error> {
    let check = Check {
        family: x,
        place: format!("attribute `{set}.{}`", a.spec.name),
    };

    let ty = *a
        .property(|x| x.r#type.as_ref())
        .ok_or_else(|| Error::NoType {
            place: check.place.clone(),
        })?;

    let checks = a.property(|x| x.checks.as_ref()).unwrap_or(&NO_CHECKS);
    let order = a.property(|x| x.byte_order.as_ref()).copied();

    let policy = match ty {
        AttrType::Unused | AttrType::Pad => return Ok(None),
        AttrType::Flag => {
            check.any(checks)?;

            Rule::Plain("NLA_FLAG")
        }
        AttrType::String => check.string(checks)?,
        AttrType::Binary => check.binary(checks)?,
        AttrType::Nest => {
            check.any(checks)?;

            match a.property(|x| x.nested_attributes.as_ref()) {
                Some(nested) => Rule::Nested(nested_name(x, nested)?),
                None => Rule::Plain("NLA_NESTED"),
            }
        }
        AttrType::IndexedArray | AttrType::NestTypeValue | AttrType::Bitfield32 => {
            return Err(unsupported(check.place, "this attribute type in a policy"));
        }
        _ => {
            let (nla, signed) = scalar(ty, order)
                .ok_or_else(|| unsupported(check.place.clone(), "this `byte-order`"))?;

            check.integer(nla, signed, checks)?
        }
    };

    Ok(Some(policy))
}

fn policy<'s>(
    x: &Family<'s>,
    set: &Set<'s, Strict>,
    name: Ident,
    comment: Option<(Ident, &'static str)>,
    attributes: Vec<&Attr<'s, Strict>>,
) -> Result<Policy, Error> {
    let prefix = x.prefix(set.spec);
    let place = |a: &Attr<'s, Strict>| format!("attribute `{}.{}`", set.spec.name, a.spec.name);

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
        max: prefix.max(format!("the max of attribute set `{}`", set.spec.name))?,
        entries,
    })
}

fn repeated(place: String, mode: &'static str, names: &[String]) -> Result<(), Error> {
    let mut seen = BTreeSet::new();

    match names.iter().find(|x| !seen.insert(x.as_str())) {
        Some(x) => Err(Error::Repeated {
            place,
            mode,
            attribute: x.clone(),
        }),
        None => Ok(()),
    }
}

fn filler(attributes: &[&Attr<'_, Strict>]) -> bool {
    attributes.iter().all(|a| {
        matches!(
            a.property(|x| x.r#type.as_ref()),
            Some(AttrType::Pad | AttrType::Unused)
        )
    })
}

struct Request<'s> {
    set: &'s Set<'s, Strict>,
    name: Ident,
    comment: (Ident, &'static str),
    attributes: Vec<&'s Attr<'s, Strict>>,
}

fn requests<'s>(x: &'s Family<'s>) -> Result<Vec<Request<'s>>, Error> {
    let family = lower(&x.spec().name);
    let commands = x.commands();

    let mut out = vec![];

    for op in x.resolved.operations() {
        let modes: Vec<(&'static str, &Vec<String>)> =
            [("do", &op.spec.r#do), ("dump", &op.spec.dump)]
                .into_iter()
                .filter_map(|(mode, x): (_, &Option<SubOperation>)| {
                    let names = x.as_ref()?.request.as_ref()?.attributes.as_ref()?;

                    (!names.is_empty()).then_some((mode, names))
                })
                .collect();

        let place = || format!("operation `{}`", op.spec.name);

        for (mode, names) in &modes {
            let set_name = op
                .spec
                .attribute_set
                .as_ref()
                .ok_or_else(|| unsupported(place(), "a request with no `attribute-set`"))?;

            let set = x.set(set_name)?;

            repeated(place(), mode, names)?;

            let attributes = names
                .iter()
                .map(|name| {
                    set.attribute(name).ok_or_else(|| Error::Reference {
                        place: place(),
                        kind: "attribute",
                        name: name.clone(),
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?;

            if filler(&attributes) {
                return Err(Error::Filler {
                    place: place(),
                    mode,
                });
            }

            let op_name = lower(&op.spec.name);

            out.push(Request {
                set,
                name: Ident::new(
                    format!("the `{mode}` request of operation `{}`", op.spec.name),
                    match modes.len() {
                        1 => format!("{family}_{op_name}_nl_policy"),
                        _ => format!("{family}_{op_name}_{mode}_nl_policy"),
                    },
                )?,
                comment: (commands.name(place(), &op.spec.name)?, mode),
                attributes,
            });
        }
    }

    Ok(out)
}

fn nested<'s>(set: &Set<'s, Strict>, a: &Attr<'s, Strict>) -> Option<(String, &'s String)> {
    match a.property(|x| x.r#type.as_ref()) {
        Some(AttrType::Nest) => a
            .property(|x| x.nested_attributes.as_ref())
            .map(|nested| (format!("{}.{}", set.spec.name, a.spec.name), nested)),
        _ => None,
    }
}

fn nests<'s>(set: &'s Set<'s, Strict>) -> impl Iterator<Item = (String, &'s String)> {
    set.attributes().filter_map(|a| nested(set, a))
}

struct Nest<'s> {
    set: &'s Set<'s, Strict>,
    attribute: String,
}

struct Walk<'s> {
    family: &'s Family<'s>,
    done: OrderMap<&'s str, Nest<'s>>,
    path: Vec<&'s str>,
}

impl<'s> Walk<'s> {
    fn visit(&mut self, attribute: String, name: &'s str) -> Result<(), Error> {
        if self.done.contains_key(name) {
            return Ok(());
        }

        if self.path.contains(&name) {
            return Err(Error::Cycle {
                set: name.to_owned(),
            });
        }

        let set = self.family.set(name)?;

        self.path.push(name);

        for (attribute, nested) in nests(set) {
            self.visit(attribute, nested)?;
        }

        self.path.pop();
        self.done.insert(name, Nest { set, attribute });

        Ok(())
    }
}

pub(crate) fn policies(x: &Family<'_>) -> Result<Vec<Policy>, Error> {
    let requests = requests(x)?;

    let mut walk = Walk {
        family: x,
        done: ordermap! {},
        path: vec![],
    };

    for request in &requests {
        for (attribute, name) in request
            .attributes
            .iter()
            .filter_map(|a| nested(request.set, a))
        {
            walk.visit(attribute, name)?;
        }
    }

    let nested = walk.done.iter().map(|(name, nest)| {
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

    let place = "the include guard of the policy header";

    let guard = Ident::new(place.to_owned(), format!("{}_NL_POLICY_H", x.upper()))?
        .behind(place.to_owned(), "_");

    unique(
        [guard.clone()]
            .into_iter()
            .chain(policies.iter().map(|p| p.name.clone())),
    )?;

    let includes = [
        vec!["#include <net/netlink.h>".to_owned()],
        vec![format!("#include <{}>", x.header)],
    ];

    Ok(x.file(
        &guard,
        includes
            .into_iter()
            .chain(policies.iter().map(Policy::render)),
    ))
}
