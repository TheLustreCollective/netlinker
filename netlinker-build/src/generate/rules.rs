use crate::Error;
use core::{cell::Cell, str::FromStr};
use proc_macro2::{Ident, TokenStream};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Request,
    Reply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sides {
    Both,
    One(Side),
}

#[derive(Clone, Debug)]
pub(crate) enum Setting {
    Rename(String),
    FieldType(String),
    Optional(Sides),
    TypeAttribute(String),
    FieldAttribute(String),
    ExternPath(String),
    OneOf,
}

enum Path {
    Family,
    Item(String),
    Field(String, String),
}

enum Rule {
    Rename(Ident),
    FieldType(Box<syn::Type>),
    Optional(Sides),
    TypeAttribute(TokenStream),
    FieldAttribute(TokenStream),
    ExternPath(syn::Path),
    OneOf,
}

struct Entry {
    text: String,
    path: Path,
    rule: Rule,
    used: Cell<bool>,
}

pub(crate) struct Rules {
    entries: Vec<Entry>,
}

#[derive(Default)]
pub(crate) struct FieldRules {
    pub(crate) rename: Option<Ident>,
    pub(crate) ty: Option<(String, syn::Type)>,
    pub(crate) optional: Option<String>,
    pub(crate) attrs: Vec<TokenStream>,
}

#[derive(Default)]
pub(crate) struct ItemRules {
    pub(crate) rename: Option<Ident>,
    pub(crate) attrs: Vec<TokenStream>,
    pub(crate) extern_path: Option<syn::Path>,
}

fn problem(text: &str, problem: &'static str) -> Error {
    Error::Setting {
        path: text.to_owned(),
        problem,
    }
}

fn path(text: &str) -> Result<Path, Error> {
    let fail = || problem(text, "a path is `.`, `<set|op>` or `<set|op>.<attribute>`");

    match text.split('.').collect::<Vec<_>>().as_slice() {
        ["", ""] => Ok(Path::Family),
        [""] => Err(fail()),
        [item] => Ok(Path::Item((*item).to_owned())),
        ["", _] | [_, ""] => Err(fail()),
        [item, attr] => Ok(Path::Field((*item).to_owned(), (*attr).to_owned())),
        _ => Err(fail()),
    }
}

fn attributes(text: &str, value: &str) -> Result<TokenStream, Error> {
    let bad = || {
        problem(
            text,
            "the value is not an outer attribute such as `#[derive(Eq)]`",
        )
    };

    let tokens = TokenStream::from_str(value).map_err(|_| bad())?;

    syn::parse::Parser::parse2(syn::Attribute::parse_outer, tokens.clone())
        .map(|_| tokens)
        .map_err(|_| bad())
}

fn rule(text: &str, path: &Path, setting: &Setting) -> Result<Rule, Error> {
    let field = matches!(path, Path::Field(..));
    let item = matches!(path, Path::Item(_));

    Ok(match setting {
        Setting::Rename(x) => Rule::Rename(
            syn::parse_str(x)
                .map_err(|_| problem(text, "the new name is not a Rust identifier"))?,
        ),
        Setting::FieldType(x) if field => Rule::FieldType(Box::new(
            syn::parse_str(x).map_err(|_| problem(text, "the value is not a Rust type"))?,
        )),
        Setting::Optional(x) if field => Rule::Optional(*x),
        Setting::FieldAttribute(x) if field => Rule::FieldAttribute(attributes(text, x)?),
        Setting::TypeAttribute(x) if !field => Rule::TypeAttribute(attributes(text, x)?),
        Setting::ExternPath(x) if item => Rule::ExternPath(
            syn::parse_str(x).map_err(|_| problem(text, "the value is not a Rust path"))?,
        ),
        Setting::OneOf if item => Rule::OneOf,
        Setting::FieldType(_) | Setting::Optional(_) | Setting::FieldAttribute(_) => {
            return Err(problem(
                text,
                "this setting needs a `<set|op>.<attribute>` path",
            ));
        }
        Setting::TypeAttribute(_) => {
            return Err(problem(text, "this setting needs a `.` or `<set|op>` path"));
        }
        Setting::ExternPath(_) => {
            return Err(problem(text, "this setting needs the path of a definition"));
        }
        Setting::OneOf => {
            return Err(problem(
                text,
                "this setting needs the path of an attribute set",
            ));
        }
    })
}

impl Rules {
    pub(crate) fn new(settings: &[(String, Setting)]) -> Result<Self, Error> {
        let entries = settings
            .iter()
            .map(|(text, setting)| {
                let path = path(text)?;

                Ok(Entry {
                    rule: rule(text, &path, setting)?,
                    text: text.clone(),
                    path,
                    used: Cell::new(false),
                })
            })
            .collect::<Result<_, Error>>()?;

        Ok(Self { entries })
    }

    fn matching(&self, f: impl Fn(&Path) -> bool) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |x| f(&x.path))
    }

    pub(crate) fn family(&self) -> Option<Ident> {
        self.matching(|x| matches!(x, Path::Family))
            .filter_map(|x| match &x.rule {
                Rule::Rename(name) => {
                    x.used.set(true);

                    Some(name.clone())
                }
                _ => None,
            })
            .last()
    }

    pub(crate) fn item(&self, owner: &str, definition: bool) -> ItemRules {
        let mut out = ItemRules::default();

        for x in self.matching(|x| match x {
            Path::Family => true,
            Path::Item(x) => x == owner,
            Path::Field(..) => false,
        }) {
            match (&x.path, &x.rule) {
                (Path::Item(_), Rule::Rename(name)) => out.rename = Some(name.clone()),
                (Path::Item(_), Rule::ExternPath(path)) if definition => {
                    out.extern_path = Some(path.clone());
                }
                (_, Rule::TypeAttribute(attrs)) => out.attrs.push(attrs.clone()),
                _ => continue,
            }

            x.used.set(true);
        }

        out
    }

    pub(crate) fn one_of(&self, set: &str) -> bool {
        self.matching(|x| matches!(x, Path::Item(x) if x == set))
            .filter(|x| matches!(x.rule, Rule::OneOf))
            .inspect(|x| x.used.set(true))
            .count()
            > 0
    }

    pub(crate) fn field(
        &self,
        op: Option<(&str, Side)>,
        set: &str,
        attr: &str,
    ) -> Result<FieldRules, Error> {
        let mut out = FieldRules::default();

        for x in &self.entries {
            let Path::Field(owner, a) = &x.path else {
                continue;
            };

            let side = op.filter(|(op, _)| op == owner).map(|(_, side)| side);

            if a != attr || (side.is_none() && owner != set) {
                continue;
            }

            match (&x.rule, side) {
                (Rule::Optional(Sides::One(_)), None) => {
                    return Err(problem(
                        &x.text,
                        "a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies",
                    ));
                }
                (Rule::Optional(Sides::One(wanted)), Some(side)) if *wanted != side => continue,
                (Rule::Rename(name), _) => out.rename = Some(name.clone()),
                (Rule::FieldType(ty), _) => out.ty = Some((x.text.clone(), ty.as_ref().clone())),
                (Rule::Optional(_), _) => out.optional = Some(x.text.clone()),
                (Rule::FieldAttribute(attrs), _) => out.attrs.push(attrs.clone()),
                (Rule::TypeAttribute(_) | Rule::ExternPath(_) | Rule::OneOf, _) => continue,
            }

            x.used.set(true);
        }

        Ok(out)
    }

    pub(crate) fn unused(&self) -> Result<(), Error> {
        let Some(x) = self.entries.iter().find(|x| !x.used.get()) else {
            return Ok(());
        };

        Err(problem(
            &x.text,
            match x.rule {
                Rule::Optional(Sides::One(Side::Request)) => {
                    "the attribute is in no request of the operation in the output"
                }
                Rule::Optional(Sides::One(Side::Reply)) => {
                    "the attribute is in no reply of the operation in the output"
                }
                Rule::OneOf => "the path names no nested attribute set in the output",
                _ => "the path matches nothing in the output",
            },
        ))
    }
}
