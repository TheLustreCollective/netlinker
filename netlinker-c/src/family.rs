use crate::{
    Error, Source,
    place::Place,
    plain,
    print::{CLOSE, OPEN, print},
    text::{Ident, Include, Line, Names, Spdx, unique},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Resolved, Set},
    spec::{AttrSet, Definition, Entry, Spec, Strict},
};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Do,
    Dump,
}

impl Mode {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Do => "do",
            Self::Dump => "dump",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

pub(crate) trait Header: Names {
    fn guard(&self) -> &Ident;

    fn body(&self) -> Result<Vec<c::Tokens>, Error>;
}

pub(crate) struct Family<'s> {
    source: &'s Source,
    license: Option<Spdx>,
    path: Line,
    pub(crate) header: Include,
    pub(crate) resolved: Resolved<'s, Strict>,
}

pub(crate) fn upper(x: &str) -> String {
    x.to_uppercase().replace('-', "_")
}

pub(crate) fn lower(x: &str) -> String {
    x.replace('-', "_")
}

pub(crate) struct Prefix(String);

impl Prefix {
    pub(crate) const fn new(x: String) -> Self {
        Self(x)
    }

    pub(crate) fn name(&self, place: Place, x: &str) -> Result<Ident, Error> {
        Ident::new(place, format!("{}{}", self.0, upper(x)))
    }

    pub(crate) fn max(&self, place: Place) -> Result<Ident, Error> {
        self.name(place, "max")
    }

    pub(crate) fn count(&self, place: Place) -> Result<Ident, Error> {
        Ok(self.max(place.clone())?.behind(place, "__"))
    }
}

fn license(source: &Source, required: Option<&str>) -> Result<Option<Spdx>, Error> {
    let found = source.license.as_deref().map(Spdx::new).transpose()?;

    match (required, &found) {
        (None, _) => Ok(found),
        (Some(required), None) => Err(Error::NoLicense {
            required: required.to_owned(),
        }),
        (Some(required), Some(found)) if found.to_string() != required => Err(Error::License {
            found: found.to_string(),
            required: required.to_owned(),
        }),
        (Some(_), Some(_)) => Ok(found),
    }
}

fn header(spec: &Spec) -> Result<Include, Error> {
    match &spec.uapi_header {
        Some(x) => Include::new("uapi-header", x.clone()),
        None => Include::new("name", format!("linux/{}.h", spec.name)),
    }
}

impl<'s> Family<'s> {
    pub(crate) fn new(source: &'s Source, required: Option<&str>) -> Result<Self, Error> {
        let license = license(source, required)?;
        let path = Line::new(&source.path)?;

        plain::check(&source.spec)?;

        let resolved = Resolved::new(&source.spec)?;

        named(&source.spec)?;

        for (op, n) in resolved
            .operations()
            .filter_map(|op| op.request.map(|n| (op, n)))
        {
            BYTE.check(
                Place::Operation(op.spec.name.clone()),
                "the command number",
                i64::from(n),
            )?;
        }

        Ok(Self {
            source,
            license,
            path,
            header: header(&source.spec)?,
            resolved,
        })
    }

    pub(crate) const fn spec(&self) -> &'s Spec {
        &self.source.spec
    }

    pub(crate) fn upper(&self) -> String {
        upper(&self.spec().name)
    }

    pub(crate) fn prefix(&self, set: &'s AttrSet<Strict>) -> Prefix {
        let base = std::iter::successors(Some(set), |x| {
            x.subset_of
                .as_deref()
                .and_then(|x| self.resolved.set(x))
                .map(|x| x.spec)
        })
        .fold(set, |_, x| x);

        Prefix(match &base.name_prefix {
            Some(x) => upper(x),
            None if base.name == self.spec().name => format!("{}_A_", self.upper()),
            None => format!("{}_A_{}_", self.upper(), upper(&base.name)),
        })
    }

    pub(crate) fn set(&self, name: &str) -> Result<&Set<'s, Strict>, Error> {
        self.resolved.set(name).ok_or_else(|| Error::Reference {
            place: Place::Spec.to_string(),
            kind: "attribute set",
            name: name.to_owned(),
        })
    }

    pub(crate) fn guard(place: Place, name: String) -> Result<Ident, Error> {
        Ok(Ident::new(place.clone(), name)?.behind(place, "_"))
    }

    pub(crate) fn file(&self, header: &impl Header) -> Result<String, Error> {
        unique(header.names())?;

        let guard = header.guard();
        let blocks = header.body()?;

        print(&quote! {
            $(if let Some(x) = &self.license => $OPEN SPDX-License-Identifier: $x $CLOSE)
            $OPEN Generated from $(&self.path) by netlinker-c. Do not edit. $CLOSE

            #ifndef $guard
            #define $guard

            $(for block in blocks join ($['\n']) => $block)

            #endif $OPEN $guard $CLOSE
        })
    }

    pub(crate) fn commands(&self) -> Prefix {
        Prefix(match &self.spec().operations.name_prefix {
            Some(x) => upper(x),
            None => format!("{}_CMD_", self.upper()),
        })
    }
}

pub(crate) struct Bounds {
    pub(crate) min: i128,
    pub(crate) max: i128,
}

impl Bounds {
    pub(crate) fn contains(&self, value: i128) -> bool {
        (self.min..=self.max).contains(&value)
    }

    pub(crate) fn check<T: Copy + Into<i128>>(
        &self,
        place: Place,
        what: &'static str,
        value: T,
    ) -> Result<T, Error> {
        match self.contains(value.into()) {
            true => Ok(value),
            false => Err(Error::Range {
                place: place.to_string(),
                what,
                value: value.into(),
                min: self.min,
                max: self.max,
            }),
        }
    }
}

pub(crate) const BYTE: Bounds = Bounds {
    min: 0,
    max: u8::MAX as i128,
};

const FAMILY_NAME: Bounds = Bounds { min: 0, max: 15 };

fn named(spec: &Spec) -> Result<(), Error> {
    let place = || Place::Family(spec.name.clone());

    let length = i64::try_from(spec.name.len())
        .map_err(|_| unsupported(place(), "a family name of this length"))?;

    FAMILY_NAME.check(place(), "the length of the name in bytes", length)?;

    Ok(())
}

pub(crate) fn first_present(
    items: &[(&'static str, bool)],
    error: impl FnOnce(&'static str) -> Error,
) -> Result<(), Error> {
    match items.iter().find(|(_, present)| *present) {
        Some((x, _)) => Err(error(x)),
        None => Ok(()),
    }
}

pub(crate) fn unsupported(place: Place, construct: &'static str) -> Error {
    Error::Unsupported {
        place: place.to_string(),
        construct,
    }
}

fn place(d: &Definition) -> Place {
    Place::Definition(d.name.clone())
}

pub(crate) fn values(d: &Definition) -> Result<Vec<(&Entry, i64)>, Error> {
    d.values()
        .ok_or_else(|| unsupported(place(d), "a named `value-start`"))?
        .map(|x| x.map_err(Error::from))
        .collect()
}

const FLAG_BIT: Bounds = Bounds { min: 0, max: 30 };

pub(crate) fn flags(d: &Definition) -> Result<Vec<(&Entry, i64)>, Error> {
    values(d)?
        .into_iter()
        .map(|(entry, bit)| Ok((entry, 1 << FLAG_BIT.check(place(d), "a flag bit", bit)?)))
        .collect()
}
