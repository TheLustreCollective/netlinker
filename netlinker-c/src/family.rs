use crate::{Error, Source, plain};
use netlinker_build::{
    resolve::{Resolved, Set},
    spec::{AttrSet, Definition, Entry, Spec, Strict},
};

pub(crate) struct Family<'s> {
    pub(crate) source: &'s Source,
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

    pub(crate) fn name(&self, x: &str) -> String {
        format!("{}{}", self.0, upper(x))
    }

    pub(crate) fn max(&self) -> String {
        self.name("max")
    }

    pub(crate) fn count(&self) -> String {
        format!("__{}", self.max())
    }
}

fn licence(source: &Source, required: Option<&str>) -> Result<(), Error> {
    match (required, &source.licence) {
        (None, _) => Ok(()),
        (Some(required), None) => Err(Error::NoLicence {
            required: required.to_owned(),
        }),
        (Some(required), Some(found)) if found != required => Err(Error::Licence {
            found: found.clone(),
            required: required.to_owned(),
        }),
        (Some(_), Some(_)) => Ok(()),
    }
}

impl<'s> Family<'s> {
    pub(crate) fn new(source: &'s Source, required: Option<&str>) -> Result<Self, Error> {
        licence(source, required)?;

        plain::check(&source.spec)?;

        Ok(Self {
            source,
            resolved: Resolved::new(&source.spec)?,
        })
    }

    pub(crate) const fn spec(&self) -> &'s Spec {
        &self.source.spec
    }

    pub(crate) fn upper(&self) -> String {
        upper(&self.spec().name)
    }

    pub(crate) fn uapi_header(&self) -> String {
        self.spec()
            .uapi_header
            .clone()
            .unwrap_or_else(|| format!("linux/{}.h", self.spec().name))
    }

    pub(crate) fn preamble(&self) -> Vec<String> {
        let licence = self
            .source
            .licence
            .iter()
            .map(|x| format!("/* SPDX-License-Identifier: {x} */"));

        licence
            .chain([format!(
                "/* Generated from {} by netlinker-c. Do not edit. */",
                self.source.path
            )])
            .collect()
    }

    pub(crate) fn prefix(&self, set: &AttrSet<Strict>) -> Prefix {
        let base = set
            .subset_of
            .as_deref()
            .and_then(|x| self.resolved.set(x))
            .map_or(set, |x| x.spec);

        Prefix(match &base.name_prefix {
            Some(x) => upper(x),
            None if base.name == self.spec().name => format!("{}_A_", self.upper()),
            None => format!("{}_A_{}_", self.upper(), upper(&base.name)),
        })
    }

    pub(crate) fn set(&self, name: &str) -> Result<&Set<'s, Strict>, Error> {
        self.resolved.set(name).ok_or_else(|| Error::Reference {
            place: "the spec".to_owned(),
            kind: "attribute set",
            name: name.to_owned(),
        })
    }

    pub(crate) fn commands(&self) -> Prefix {
        Prefix(match &self.spec().operations.name_prefix {
            Some(x) => upper(x),
            None => format!("{}_CMD_", self.upper()),
        })
    }
}

pub(crate) fn guard(x: &str) -> String {
    x.chars()
        .map(|c| match c.is_ascii_alphanumeric() {
            true => c.to_ascii_uppercase(),
            false => '_',
        })
        .collect()
}

pub(crate) fn text(lines: Vec<String>) -> String {
    let mut x = lines.join("\n");

    x.push('\n');

    x
}

pub(crate) const fn unsupported(place: String, construct: &'static str) -> Error {
    Error::Unsupported { place, construct }
}

fn place(d: &Definition) -> String {
    format!("definition `{}`", d.name)
}

pub(crate) fn values(d: &Definition) -> Result<Vec<(&Entry, i64)>, Error> {
    d.values()
        .ok_or_else(|| unsupported(place(d), "a named `value-start`"))?
        .map(|x| x.map_err(Error::from))
        .collect()
}

const LARGEST_FLAG_BIT: i64 = 30;

pub(crate) fn flags(d: &Definition) -> Result<Vec<(&Entry, i64)>, Error> {
    values(d)?
        .into_iter()
        .map(|(entry, bit)| match bit {
            0..=LARGEST_FLAG_BIT => Ok((entry, 1 << bit)),
            _ => Err(Error::Range {
                place: place(d),
                what: "a flag bit",
                value: bit,
                min: 0,
                max: LARGEST_FLAG_BIT,
            }),
        })
        .collect()
}
