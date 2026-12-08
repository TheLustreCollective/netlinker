use crate::{
    Error,
    family::{Bounds, Family, first_present, flags, unsupported, upper, values},
    nest::Shape,
    place::Place,
    policy::{
        Bound, Record, Rule,
        limit::{End, Int, Limit},
        nested_name,
        nla::{Nla, scalar},
    },
    text::Ident,
    uapi,
};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrSet, AttrType, Checks, Definition, DefinitionType, Entry, Literal, Strict},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(crate) enum Side {
    Request,
    Reply,
}

enum Mask<'a> {
    Named(&'a str),
    Definition(&'a Definition),
}

enum Derived<'a> {
    Nothing,
    Mask(&'a Definition),
    Range {
        min: Option<(i128, Bound)>,
        max: (i128, Bound),
    },
    Gap(&'a str),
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
    side: Side,
    set: &'a AttrSet<Strict>,
    attribute: &'a str,
    place: Place,
}

impl<'a> Check<'a> {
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
            self.place.clone(),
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

    fn mask(&self, x: &Mask<'_>) -> Result<i64, Error> {
        let d = match *x {
            Mask::Definition(d) => d,
            Mask::Named(name) => self
                .family
                .resolved
                .definition(name)
                .filter(|d| d.r#type == DefinitionType::Flags)
                .ok_or_else(|| Error::Reference {
                    place: self.place.to_string(),
                    kind: "flags definition",
                    name: name.to_owned(),
                })?,
        };

        Ok(flags(d)?.iter().fold(0, |mask, (_, bit)| mask | bit))
    }

    fn entry(
        &self,
        what: &'static str,
        d: &Definition,
        entries: &[(&Entry, i64)],
        value: i64,
        bounds: &Bounds,
    ) -> Result<(i128, Bound), Error> {
        let named = entries
            .iter()
            .rev()
            .find(|(_, x)| *x == value)
            .filter(|_| uapi::foreign(d).is_none());

        match named {
            Some((entry, _)) => Ok((
                bounds.check(self.place.clone(), what, value)?.into(),
                Bound::Name(uapi::member(self.family, d, entry)?),
            )),
            None => self.literal(what, &Literal::Int(value), bounds),
        }
    }

    fn range<'d>(
        &self,
        d: &'d Definition,
        nla: Nla,
        bounds: &Bounds,
    ) -> Result<Derived<'d>, Error> {
        let entries = values(d)?;
        let distinct: BTreeSet<i64> = entries.iter().map(|(_, x)| *x).collect();

        let gap = distinct
            .iter()
            .zip(distinct.iter().skip(1))
            .any(|(a, b)| i128::from(*b) - i128::from(*a) > 1);

        let (Some(low), Some(high)) = (distinct.first(), distinct.last()) else {
            return Ok(Derived::Nothing);
        };

        if gap {
            return Ok(Derived::Gap(&d.name));
        }

        Ok(Derived::Range {
            min: (*low != 0 || nla.signed())
                .then(|| self.entry("min", d, &entries, *low, bounds))
                .transpose()?,
            max: self.entry("max", d, &entries, *high, bounds)?,
        })
    }

    fn derived(
        &self,
        a: &Attr<'_, Strict>,
        nla: Nla,
        bounds: &Bounds,
    ) -> Result<Derived<'a>, Error> {
        let Some(d) = a
            .property(|x| x.r#enum.as_ref())
            .and_then(|x| self.family.resolved.definition(x))
        else {
            return Ok(Derived::Nothing);
        };

        let as_flags = a.property(|x| x.enum_as_flags.as_ref()) == Some(&true);

        match (d.r#type, as_flags) {
            (DefinitionType::Flags, _) | (DefinitionType::Enum, true) => Ok(Derived::Mask(d)),
            (DefinitionType::Enum, false) => self.range(d, nla, bounds),
            (DefinitionType::Const | DefinitionType::Struct, _) => Ok(Derived::Nothing),
        }
    }

    fn integer(
        &self,
        a: &Attr<'_, Strict>,
        nla: Nla,
        int: Int,
        checks: &Checks,
    ) -> Result<Rule, Error> {
        let bounds = int.bounds();

        let derived = match (self.side, &checks.flags_mask) {
            (Side::Request, None) => self.derived(a, nla, &bounds)?,
            (Side::Reply, _) | (Side::Request, Some(_)) => Derived::Nothing,
        };

        let mask = match (&checks.flags_mask, &derived) {
            (Some(name), _) => Some(Mask::Named(name)),
            (None, Derived::Mask(d)) => Some(Mask::Definition(d)),
            (None, _) => None,
        };

        self.forbid(&[
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
            ("flags-mask", nla.signed() && mask.is_some()),
        ])?;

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

        let (min, max) = match derived {
            Derived::Nothing | Derived::Mask(_) => (min, max),
            Derived::Range {
                min: low,
                max: high,
            } => (min.or(low), max.or(Some(high))),
            Derived::Gap(name) if min.is_none() && max.is_none() => {
                return Err(Error::Gap {
                    place: self.place.to_string(),
                    definition: name.to_owned(),
                });
            }
            Derived::Gap(_) => (min, max),
        };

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

        match (mask, min.map(|(_, x)| x), max.map(|(_, x)| x), short) {
            (Some(mask), None, None, _) => Ok(Rule::Mask(nla, self.mask(&mask)?)),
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

pub(crate) fn entry(
    x: &Family<'_>,
    set: &Set<'_, Strict>,
    a: &Attr<'_, Strict>,
    side: Side,
) -> Result<Option<Rule>, Error> {
    let check = Check {
        family: x,
        side,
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

            check.integer(a, nla, int, checks)?
        }
    };

    Ok(Some(policy))
}
