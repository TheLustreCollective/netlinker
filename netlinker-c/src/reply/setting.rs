use crate::{
    Error,
    family::{Family, unsupported},
    nest::Shape,
    place::Place,
};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, Strict},
};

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
            "a path is `.`, `<set|op>` or `<set|op>.<attribute>`",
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
}

fn flag_or_list(a: &Attr<'_, Strict>) -> bool {
    a.property(|x| x.r#type.as_ref()) == Some(&AttrType::Flag)
        || a.property(|x| x.multi_attr.as_ref()) == Some(&true)
}

impl<'b> Settings<'b> {
    pub(crate) fn new(x: &Family<'_>, list: &'b [(String, Setting)]) -> Result<Self, Error> {
        let mut out = Self {
            optional: vec![],
            one_of: vec![],
        };

        for (text, setting) in list {
            match (setting, path(text)?) {
                (Setting::Optional(sides), Path::Field(owner, attribute)) => {
                    out.optional
                        .push(optional(x, text, (owner, attribute), *sides)?);
                }
                (Setting::Optional(_), Path::Item(_)) => {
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

        Ok(out)
    }

    fn choice(&self, set: &Set<'_, Strict>) -> Result<(), Error> {
        let fixed = set.attributes().find(|a| {
            !matches!(Shape::new(a), Some(Shape::Filler))
                && !self.nested(&set.spec.name, &a.spec.name)
        });

        match fixed {
            Some(a) => Err(unsupported(
                Place::Attribute(set.spec.name.clone(), a.spec.name.clone()),
                "one_of on an attribute that is not optional",
            )),
            None => Ok(()),
        }
    }

    pub(crate) fn nested(&self, set: &str, attribute: &str) -> bool {
        self.optional
            .iter()
            .any(|x| x.attribute == attribute && x.owner == set && x.sides == Sides::Both)
    }

    pub(crate) fn reply(&self, op: &str, set: &str, attribute: &str) -> bool {
        self.optional.iter().any(|x| {
            x.attribute == attribute
                && match x.sides {
                    Sides::Both => x.owner == op || x.owner == set,
                    Sides::Reply => x.owner == op,
                    Sides::Request => false,
                }
        })
    }

    pub(crate) fn one_of(&self, set: &str) -> bool {
        self.one_of.contains(&set)
    }
}

fn optional<'b>(
    x: &Family<'_>,
    text: &str,
    (owner, attribute): (&'b str, &'b str),
    sides: Sides,
) -> Result<Optional<'b>, Error> {
    let op = x.resolved.operation(owner);
    let set = x.resolved.set(owner);

    if op.is_none() && set.is_none() {
        return Err(reference(text, "attribute set or operation", owner));
    }

    if op.is_none() && sides != Sides::Both {
        return Err(problem(
            text,
            "a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies",
        ));
    }

    let of_op = op
        .and_then(|op| op.spec.attribute_set.as_deref())
        .and_then(|name| x.resolved.set(name));

    let found = [set, of_op]
        .into_iter()
        .flatten()
        .find_map(|set| set.attribute(attribute))
        .ok_or_else(|| reference(text, "attribute", attribute))?;

    match flag_or_list(found) {
        true => Err(problem(
            text,
            "optional needs an attribute that is not a flag or multi-attr",
        )),
        false => Ok(Optional {
            owner,
            attribute,
            sides,
        }),
    }
}
