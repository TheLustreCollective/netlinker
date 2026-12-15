mod partial;
mod walked;

use crate::{
    Error,
    family::{Family, unsupported},
    nest::Shape,
    place::Place,
    text::Ident,
};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, Strict},
};
use partial::{Partial, partial};
pub(crate) use walked::Walk;
use walked::{Walked, walked};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sides {
    Both,
    Request,
    Reply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Optional(Sides),
    OneOf,
    Push,
    PushValues,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fill {
    Whole,
    Partial,
}

impl Fill {
    pub(crate) fn put(self, tag: &Ident) -> Ident {
        match self {
            Self::Whole => tag.between("", "_put"),
            Self::Partial => tag.between("", "_put_partial"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Plain,
    Optional,
    Walked(Walk),
}

impl Mark {
    const fn new(optional: bool, walk: Option<Walk>) -> Self {
        match (optional, walk) {
            (_, Some(x)) => Self::Walked(x),
            (true, None) => Self::Optional,
            (false, None) => Self::Plain,
        }
    }
}

enum Path<'t> {
    Item(&'t str),
    Field(&'t str, &'t str),
}

fn problem(text: &str, problem: &'static str) -> Error {
    netlinker_build::Error::Setting {
        path: text.to_owned(),
        problem,
    }
    .into()
}

fn path(text: &str) -> Result<Path<'_>, Error> {
    match text.split('.').collect::<Vec<_>>().as_slice() {
        [item] if !item.is_empty() => Ok(Path::Item(item)),
        [owner, attribute] if !owner.is_empty() && !attribute.is_empty() => {
            Ok(Path::Field(owner, attribute))
        }
        _ => Err(problem(
            text,
            "a path is `<set|op>` or `<set|op>.<attribute>`",
        )),
    }
}

fn reference(text: &str, kind: &'static str, name: &str) -> Error {
    Error::Reference {
        place: format!("setting `{text}`"),
        kind,
        name: name.to_owned(),
    }
}

struct Optional<'b> {
    owner: &'b str,
    attribute: &'b str,
    sides: Sides,
}

pub(crate) struct Settings<'b> {
    optional: Vec<Optional<'b>>,
    one_of: Vec<&'b str>,
    walked: Vec<Walked<'b>>,
    partial: Vec<Partial<'b>>,
}

fn flag_or_list(a: &Attr<'_, Strict>) -> bool {
    a.property(|x| x.r#type.as_ref()) == Some(&AttrType::Flag)
        || a.property(|x| x.multi_attr.as_ref()) == Some(&true)
}

impl<'b> Settings<'b> {
    pub(crate) fn new(
        x: &Family<'_>,
        list: &'b [(String, Setting)],
        replied: impl Fn(&str, &str) -> bool,
    ) -> Result<Self, Error> {
        let mut out = Self {
            optional: vec![],
            one_of: vec![],
            walked: vec![],
            partial: vec![],
        };

        for (text, setting) in list {
            match (setting, path(text)?) {
                (Setting::Optional(sides), Path::Field(owner, attribute)) => {
                    out.optional
                        .push(optional(x, text, (owner, attribute), *sides)?);
                }
                (Setting::Push, Path::Field(owner, attribute)) => {
                    out.walked
                        .push(walked(x, text, (owner, attribute), &replied, Walk::Push)?);
                }
                (Setting::PushValues, Path::Field(owner, attribute)) => {
                    out.walked
                        .push(walked(x, text, (owner, attribute), &replied, Walk::Values)?);
                }
                (Setting::Partial, Path::Field(op, attribute)) => {
                    out.partial.push(partial(x, text, (op, attribute))?);
                }
                (
                    Setting::Optional(_) | Setting::Push | Setting::PushValues | Setting::Partial,
                    Path::Item(_),
                ) => {
                    return Err(problem(
                        text,
                        "this setting needs a `<set|op>.<attribute>` path",
                    ));
                }
                (Setting::OneOf, Path::Item(set)) => match x.resolved.set(set) {
                    Some(_) => out.one_of.push(set),
                    None => return Err(reference(text, "attribute set", set)),
                },
                (Setting::OneOf, Path::Field(..)) => {
                    return Err(problem(
                        text,
                        "this setting needs the path of an attribute set",
                    ));
                }
            }
        }

        for set in &out.one_of {
            out.choice(x.set(set)?)?;
        }

        out.apart()?;

        Ok(out)
    }

    fn apart(&self) -> Result<(), Error> {
        let both = self
            .walked
            .iter()
            .filter(|x| x.walk == Walk::Values)
            .find(|v| {
                self.walked
                    .iter()
                    .any(|p| p.walk == Walk::Push && p.overlaps(v))
            });

        if let Some(x) = both {
            return Err(Error::ValuesPushed {
                path: x.path.to_owned(),
            });
        }

        let walked = self
            .partial
            .iter()
            .find(|x| self.walk(&[x.op, &x.set], x.attribute).is_some());

        match walked {
            Some(x) => Err(problem(
                x.path,
                "partial needs a pulled list, but push or push-values names the list",
            )),
            None => Ok(()),
        }
    }

    pub(crate) fn fill(&self, op: &str) -> Fill {
        match self.partial.iter().any(|x| x.op == op) {
            true => Fill::Partial,
            false => Fill::Whole,
        }
    }

    fn choice(&self, set: &Set<'_, Strict>) -> Result<(), Error> {
        let fixed = set.attributes().find(|a| {
            !matches!(Shape::new(a), Some(Shape::Filler))
                && self.nested(&set.spec.name, &a.spec.name) != Mark::Optional
        });

        match fixed {
            Some(a) => Err(unsupported(
                Place::Attribute(set.spec.name.clone(), a.spec.name.clone()),
                "one_of on an attribute that is not optional",
            )),
            None => Ok(()),
        }
    }

    fn walk(&self, owners: &[&str], attribute: &str) -> Option<Walk> {
        self.walked
            .iter()
            .find(|x| x.attribute == attribute && owners.contains(&x.owner))
            .map(|x| x.walk)
    }

    pub(crate) fn values(&self, set: &str) -> Option<&str> {
        self.walked
            .iter()
            .find(|x| x.walk == Walk::Values && x.item.as_deref() == Some(set))
            .map(|x| x.path)
    }

    pub(crate) fn nested(&self, set: &str, attribute: &str) -> Mark {
        let optional = self
            .optional
            .iter()
            .any(|x| x.attribute == attribute && x.owner == set && x.sides == Sides::Both);

        Mark::new(optional, self.walk(&[set], attribute))
    }

    pub(crate) fn reply(&self, op: &str, set: &str, attribute: &str) -> Mark {
        let optional = self.optional.iter().any(|x| {
            x.attribute == attribute
                && match x.sides {
                    Sides::Both => x.owner == op || x.owner == set,
                    Sides::Reply => x.owner == op,
                    Sides::Request => false,
                }
        });

        Mark::new(optional, self.walk(&[op, set], attribute))
    }

    pub(crate) fn one_of(&self, set: &str) -> bool {
        self.one_of.contains(&set)
    }
}

struct Owner<'x, 's> {
    op: bool,
    sets: [Option<&'x Set<'s, Strict>>; 2],
}

impl<'x, 's> Owner<'x, 's> {
    fn new(x: &'x Family<'s>, text: &str, owner: &str) -> Result<Self, Error> {
        let op = x.resolved.operation(owner);
        let set = x.resolved.set(owner);

        if op.is_none() && set.is_none() {
            return Err(reference(text, "attribute set or operation", owner));
        }

        let of_op = op
            .and_then(|op| op.spec.attribute_set.as_deref())
            .and_then(|name| x.resolved.set(name));

        Ok(Self {
            op: op.is_some(),
            sets: [set, of_op],
        })
    }

    fn attribute(
        &self,
        text: &str,
        attribute: &str,
    ) -> Result<(&'x Set<'s, Strict>, &'x Attr<'s, Strict>), Error> {
        self.sets
            .into_iter()
            .flatten()
            .find_map(|set| set.attribute(attribute).map(|a| (set, a)))
            .ok_or_else(|| reference(text, "attribute", attribute))
    }
}

fn one_side(text: &str, op: bool, sides: Sides) -> Result<(), Error> {
    match op || sides == Sides::Both {
        true => Ok(()),
        false => Err(problem(
            text,
            "a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies",
        )),
    }
}

fn plain(text: &str, found: &Attr<'_, Strict>) -> Result<(), Error> {
    match flag_or_list(found) {
        true => Err(problem(
            text,
            "optional needs an attribute that is not a flag or multi-attr",
        )),
        false => Ok(()),
    }
}

fn optional<'b>(
    x: &Family<'_>,
    text: &str,
    (owner, attribute): (&'b str, &'b str),
    sides: Sides,
) -> Result<Optional<'b>, Error> {
    let found = Owner::new(x, text, owner)?;

    one_side(text, found.op, sides)?;
    plain(text, found.attribute(text, attribute)?.1)?;

    Ok(Optional {
        owner,
        attribute,
        sides,
    })
}
