use super::{Owner, problem};
use crate::{Error, family::Family, nest::Shape};
use netlinker_build::{resolve::Attr, spec::Strict};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Walk {
    Push,
    Values,
}

pub(super) struct Walked<'b> {
    pub(super) path: &'b str,
    pub(super) owner: &'b str,
    pub(super) attribute: &'b str,
    set: String,
    pub(super) item: Option<String>,
    pub(super) walk: Walk,
}

impl Walked<'_> {
    fn whole(&self) -> bool {
        self.owner == self.set
    }

    pub(super) fn overlaps(&self, other: &Self) -> bool {
        let owners = self.owner == other.owner || self.whole() || other.whole();

        self.attribute == other.attribute && self.set == other.set && owners
    }
}

fn pushable(found: &Attr<'_, Strict>, replied: bool) -> bool {
    found.property(|x| x.multi_attr.as_ref()) == Some(&true) && replied
}

fn item(text: &str, found: &Attr<'_, Strict>, walk: Walk) -> Result<Option<String>, Error> {
    match (walk, Shape::new(found)) {
        (Walk::Push, _) => Ok(None),
        (Walk::Values, Some(Shape::Nest(set))) => Ok(set.cloned()),
        (Walk::Values, _) => Err(Error::ValuesOfScalars {
            path: text.to_owned(),
        }),
    }
}

fn unlisted(text: &str, walk: Walk) -> Error {
    match walk {
        Walk::Push => problem(text, "push needs a `multi-attr` attribute of a reply"),
        Walk::Values => Error::ValuesNotList {
            path: text.to_owned(),
        },
    }
}

pub(super) fn walked<'b>(
    x: &Family<'_>,
    text: &'b str,
    (owner, attribute): (&'b str, &'b str),
    replied: impl Fn(&str, &str) -> bool,
    walk: Walk,
) -> Result<Walked<'b>, Error> {
    let (set, found) = Owner::new(x, text, owner)?.attribute(text, attribute)?;

    match pushable(found, replied(owner, attribute)) {
        true => Ok(Walked {
            path: text,
            owner,
            attribute,
            set: set.spec.name.clone(),
            item: item(text, found, walk)?,
            walk,
        }),
        false => Err(unlisted(text, walk)),
    }
}
