use crate::Error;
use std::{
    collections::{BTreeMap, btree_map::Entry as Slot},
    fmt,
};

const KEYWORDS: [&str; 46] = [
    "alignas",
    "alignof",
    "asm",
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

fn spelled(place: &str, c: &str) -> Result<(), Error> {
    let first = c.chars().next().is_some_and(|x| !x.is_ascii_digit());

    match first && c.chars().all(|x| x.is_ascii_alphanumeric() || x == '_') {
        true => Ok(()),
        false => Err(Error::Name {
            place: place.to_owned(),
            name: c.to_owned(),
        }),
    }
}

#[derive(Clone)]
pub(crate) struct Ident {
    place: String,
    c: String,
}

impl Ident {
    pub(crate) fn new(place: String, c: String) -> Result<Self, Error> {
        spelled(&place, &c)?;

        match (KEYWORDS.contains(&c.as_str()), c.starts_with('_')) {
            (true, _) => Err(Error::Keyword { place, name: c }),
            (false, true) => Err(Error::Reserved { place, name: c }),
            (false, false) => Ok(Self { place, c }),
        }
    }

    pub(crate) fn behind(&self, place: String, fixed: &'static str) -> Self {
        Self {
            place,
            c: format!("{fixed}{}", self.c),
        }
    }
}

impl fmt::Display for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.c)
    }
}

pub(crate) fn unique(names: impl IntoIterator<Item = Ident>) -> Result<(), Error> {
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

#[derive(Clone)]
pub(crate) struct Macro(String);

impl Macro {
    pub(crate) fn new(place: &str, c: &str) -> Result<Self, Error> {
        spelled(place, c)?;

        Ok(Self(c.to_owned()))
    }
}

impl fmt::Display for Macro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn escaped(x: &str) -> String {
    x.replace("/*", "/ *").replace("*/", "* /")
}

fn printable(
    place: String,
    construct: &'static str,
    mut x: impl Iterator<Item = char>,
) -> Result<(), Error> {
    match x.any(char::is_control) {
        true => Err(Error::Unsupported { place, construct }),
        false => Ok(()),
    }
}

pub(crate) struct Doc<'s>(&'s str);

impl<'s> Doc<'s> {
    pub(crate) fn new(place: String, x: &'s str) -> Result<Self, Error> {
        printable(
            place,
            "a control character in a doc",
            x.chars().filter(|c| !c.is_whitespace()),
        )?;

        Ok(Self(x))
    }

    pub(crate) fn words(&self) -> impl Iterator<Item = String> + 's {
        self.0.split_whitespace().map(escaped)
    }
}

pub(crate) struct Line(String);

impl Line {
    pub(crate) fn new(x: &str) -> Result<Self, Error> {
        printable(x.to_owned(), "a control character in the path", x.chars())?;

        Ok(Self(escaped(x)))
    }
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub(crate) struct Quoted(String);

impl Quoted {
    pub(crate) fn new(place: String, x: &str) -> Result<Self, Error> {
        printable(place, "a control character in a string", x.chars())?;

        Ok(Self(
            x.chars()
                .flat_map(|c| match c {
                    '"' | '\\' | '?' => vec!['\\', c],
                    _ => vec![c],
                })
                .collect(),
        ))
    }
}

impl fmt::Display for Quoted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"", self.0)
    }
}

pub(crate) struct Include(String);

impl Include {
    pub(crate) fn new(key: &'static str, value: String) -> Result<Self, Error> {
        let plain = value.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        });

        match plain {
            true => Ok(Self(value)),
            false => Err(Error::Header { key, value }),
        }
    }

    pub(crate) fn guard(&self) -> String {
        self.0
            .chars()
            .map(|c| match c.is_ascii_alphanumeric() {
                true => c.to_ascii_uppercase(),
                false => '_',
            })
            .collect()
    }
}

impl fmt::Display for Include {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub(crate) struct Spdx(String);

impl Spdx {
    pub(crate) fn new(x: &str) -> Result<Self, Error> {
        match x
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .-+:()".contains(c))
        {
            true => Ok(Self(x.to_owned())),
            false => Err(Error::Spdx {
                found: x.to_owned(),
            }),
        }
    }
}

impl fmt::Display for Spdx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
