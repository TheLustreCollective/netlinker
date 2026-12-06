use crate::{
    Error, Source, plain,
    text::{Ident, Include, Line, Spdx},
};
use netlinker_build::{
    resolve::{Resolved, Set},
    spec::{AttrSet, Definition, Entry, Spec, Strict},
};

pub(crate) struct Family<'s> {
    source: &'s Source,
    licence: Option<Spdx>,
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

    pub(crate) fn name(&self, place: String, x: &str) -> Result<Ident, Error> {
        Ident::new(place, format!("{}{}", self.0, upper(x)))
    }

    pub(crate) fn max(&self, place: String) -> Result<Ident, Error> {
        self.name(place, "max")
    }

    pub(crate) fn count(&self, place: String) -> Result<Ident, Error> {
        Ok(self.max(place.clone())?.behind(place, "__"))
    }
}

fn licence(source: &Source, required: Option<&str>) -> Result<Option<Spdx>, Error> {
    let found = source.licence.as_deref().map(Spdx::new).transpose()?;

    match (required, &found) {
        (None, _) => Ok(found),
        (Some(required), None) => Err(Error::NoLicence {
            required: required.to_owned(),
        }),
        (Some(required), Some(found)) if found.to_string() != required => Err(Error::Licence {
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
        let licence = licence(source, required)?;
        let path = Line::new(&source.path)?;

        plain::check(&source.spec)?;

        let resolved = Resolved::new(&source.spec)?;

        named(&source.spec)?;

        resolved
            .operations()
            .filter_map(|op| op.request.map(|n| (op, n)))
            .try_for_each(|(op, n)| {
                byte(
                    format!("operation `{}`", op.spec.name),
                    "the command number",
                    i64::from(n),
                )
            })?;

        Ok(Self {
            source,
            licence,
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

    fn preamble(&self) -> Vec<String> {
        let licence = self
            .licence
            .iter()
            .map(|x| format!("/* SPDX-License-Identifier: {x} */"));

        licence
            .chain([format!(
                "/* Generated from {} by netlinker-c. Do not edit. */",
                self.path
            )])
            .collect()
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
            place: "the spec".to_owned(),
            kind: "attribute set",
            name: name.to_owned(),
        })
    }

    pub(crate) fn file(
        &self,
        guard: &Ident,
        blocks: impl IntoIterator<Item = Vec<String>>,
    ) -> String {
        let mut out = self.preamble();

        out.extend([
            String::new(),
            format!("#ifndef {guard}"),
            format!("#define {guard}"),
        ]);

        for block in blocks {
            out.push(String::new());
            out.extend(block);
        }

        out.extend([String::new(), format!("#endif /* {guard} */")]);

        text(out)
    }

    pub(crate) fn commands(&self) -> Prefix {
        Prefix(match &self.spec().operations.name_prefix {
            Some(x) => upper(x),
            None => format!("{}_CMD_", self.upper()),
        })
    }
}

fn text(lines: Vec<String>) -> String {
    let mut x = lines.join("\n");

    x.push('\n');

    x
}

pub(crate) fn byte(place: String, what: &'static str, value: i64) -> Result<(), Error> {
    match u8::try_from(value) {
        Ok(_) => Ok(()),
        Err(_) => Err(Error::Range {
            place,
            what,
            value,
            min: 0,
            max: i64::from(u8::MAX),
        }),
    }
}

const LONGEST_FAMILY_NAME: u8 = 15;

fn named(spec: &Spec) -> Result<(), Error> {
    let place = || format!("the family `{}`", spec.name);
    let length = spec.name.len();

    match length <= usize::from(LONGEST_FAMILY_NAME) {
        true => Ok(()),
        false => Err(Error::Range {
            place: place(),
            what: "the length of the name in bytes",
            value: i64::try_from(length)
                .map_err(|_| unsupported(place(), "a family name of this length"))?,
            min: 0,
            max: i64::from(LONGEST_FAMILY_NAME),
        }),
    }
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
