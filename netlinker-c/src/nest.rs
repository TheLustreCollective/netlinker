use crate::{Error, family::Family};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, Strict},
};
use ordermap::{OrderMap, ordermap};

pub(crate) enum Shape<'s> {
    Filler,
    Nest(Option<&'s String>),
    Other(AttrType),
}

impl<'s> Shape<'s> {
    pub(crate) fn new(a: &Attr<'s, Strict>) -> Option<Self> {
        a.property(|x| x.r#type.as_ref()).map(|ty| match ty {
            AttrType::Pad | AttrType::Unused => Self::Filler,
            AttrType::Nest => Self::Nest(a.property(|x| x.nested_attributes.as_ref())),
            x => Self::Other(*x),
        })
    }
}

pub(crate) fn nested<'s>(
    set: &Set<'s, Strict>,
    a: &Attr<'s, Strict>,
) -> Option<(String, &'s String)> {
    match Shape::new(a) {
        Some(Shape::Nest(Some(nested))) => {
            Some((format!("{}.{}", set.spec.name, a.spec.name), nested))
        }
        _ => None,
    }
}

pub(crate) struct Nest<'s> {
    pub(crate) set: &'s Set<'s, Strict>,
    pub(crate) attribute: String,
}

struct Walk<'s> {
    family: &'s Family<'s>,
    done: OrderMap<&'s str, Nest<'s>>,
    path: Vec<&'s str>,
}

impl<'s> Walk<'s> {
    fn visit(&mut self, attribute: String, name: &'s str) -> Result<(), Error> {
        if self.done.contains_key(name) {
            return Ok(());
        }

        if self.path.contains(&name) {
            return Err(Error::Cycle {
                set: name.to_owned(),
            });
        }

        let set = self.family.set(name)?;

        self.path.push(name);

        for (attribute, nested) in set.attributes().filter_map(|a| nested(set, a)) {
            self.visit(attribute, nested)?;
        }

        self.path.pop();
        self.done.insert(name, Nest { set, attribute });

        Ok(())
    }
}

pub(crate) fn sets<'s>(
    family: &'s Family<'s>,
    roots: impl IntoIterator<Item = (String, &'s String)>,
) -> Result<OrderMap<&'s str, Nest<'s>>, Error> {
    let mut walk = Walk {
        family,
        done: ordermap! {},
        path: vec![],
    };

    for (attribute, name) in roots {
        walk.visit(attribute, name)?;
    }

    Ok(walk.done)
}
