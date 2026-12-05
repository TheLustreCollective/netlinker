use crate::{Error, Source, plain};
use netlinker_build::{
    resolve::{Resolved, Set},
    spec::{AttrSet, Definition, Entry, Spec, Strict},
};
use std::collections::{BTreeMap, btree_map::Entry as Slot};

pub(crate) struct Family<'s> {
    pub(crate) source: &'s Source,
    pub(crate) licence: Option<String>,
    pub(crate) header: String,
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

#[derive(Clone)]
pub(crate) struct Name {
    pub(crate) place: String,
    pub(crate) c: String,
}

const KEYWORDS: [&str; 59] = [
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_BitInt",
    "_Bool",
    "_Complex",
    "_Decimal128",
    "_Decimal32",
    "_Decimal64",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "alignas",
    "alignof",
    "auto",
    "bool",
    "break",
    "case",
    "char",
    "const",
    "constexpr",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "false",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "nullptr",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "struct",
    "switch",
    "thread_local",
    "true",
    "typedef",
    "typeof",
    "typeof_unqual",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
];

pub(crate) fn bare(x: &Name) -> Result<(), Error> {
    match KEYWORDS.contains(&x.c.as_str()) {
        true => Err(Error::Keyword {
            place: x.place.clone(),
            name: x.c.clone(),
        }),
        false => Ok(()),
    }
}

pub(crate) fn unique(names: impl IntoIterator<Item = Name>) -> Result<(), Error> {
    let mut seen = BTreeMap::<String, String>::new();

    names.into_iter().try_for_each(|x| match seen.entry(x.c) {
        Slot::Occupied(first) => Err(Error::Collision {
            first: first.get().clone(),
            second: x.place,
            name: first.key().clone(),
        }),
        Slot::Vacant(slot) => {
            slot.insert(x.place);

            Ok(())
        }
    })
}

pub(crate) fn printable(
    place: impl Fn() -> String,
    construct: &'static str,
    x: &str,
) -> Result<(), Error> {
    match x.chars().any(char::is_control) {
        true => Err(unsupported(place(), construct)),
        false => Ok(()),
    }
}

pub(crate) fn comment(x: &str) -> String {
    x.replace("/*", "/ *").replace("*/", "* /")
}

fn spdx(x: &str) -> Result<String, Error> {
    match x
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || " .-+:()".contains(c))
    {
        true => Ok(x.to_owned()),
        false => Err(Error::Spdx {
            found: x.to_owned(),
        }),
    }
}

fn licence(source: &Source, required: Option<&str>) -> Result<Option<String>, Error> {
    let found = source.licence.as_deref().map(spdx).transpose()?;

    match (required, &found) {
        (None, _) => Ok(found),
        (Some(required), None) => Err(Error::NoLicence {
            required: required.to_owned(),
        }),
        (Some(required), Some(found)) if found != required => Err(Error::Licence {
            found: found.clone(),
            required: required.to_owned(),
        }),
        (Some(_), Some(_)) => Ok(found),
    }
}

fn header(spec: &Spec) -> Result<String, Error> {
    let (key, value) = match &spec.uapi_header {
        Some(x) => ("uapi-header", x.clone()),
        None => ("name", format!("linux/{}.h", spec.name)),
    };

    path(key, value)
}

pub(crate) fn path(key: &'static str, value: String) -> Result<String, Error> {
    let plain = value.split('/').all(|part| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    });

    match plain {
        true => Ok(value),
        false => Err(Error::Header { key, value }),
    }
}

impl<'s> Family<'s> {
    pub(crate) fn new(source: &'s Source, required: Option<&str>) -> Result<Self, Error> {
        let licence = licence(source, required)?;

        printable(
            || source.path.clone(),
            "a control character in the path",
            &source.path,
        )?;

        plain::check(&source.spec)?;

        Ok(Self {
            source,
            licence,
            header: header(&source.spec)?,
            resolved: Resolved::new(&source.spec)?,
        })
    }

    pub(crate) const fn spec(&self) -> &'s Spec {
        &self.source.spec
    }

    pub(crate) fn upper(&self) -> String {
        upper(&self.spec().name)
    }

    pub(crate) fn preamble(&self) -> Vec<String> {
        let licence = self
            .licence
            .iter()
            .map(|x| format!("/* SPDX-License-Identifier: {x} */"));

        licence
            .chain([format!(
                "/* Generated from {} by netlinker-c. Do not edit. */",
                comment(&self.source.path)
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
        guard: &str,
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

pub(crate) fn guard(x: &str) -> String {
    x.chars()
        .map(|c| match c.is_ascii_alphanumeric() {
            true => c.to_ascii_uppercase(),
            false => '_',
        })
        .collect()
}

fn text(lines: Vec<String>) -> String {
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
