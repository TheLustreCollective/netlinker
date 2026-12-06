use crate::{
    Error,
    family::{Bounds, Family, first_present, flags, unsupported, upper},
    nest::Shape,
    place::Place,
    policy::{
        Bound, Record, Rule,
        limit::{End, Int, Limit},
        nested_name,
        nla::{Nla, scalar},
    },
    text::Ident,
};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrSet, AttrType, Checks, DefinitionType, Literal, Strict},
};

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
