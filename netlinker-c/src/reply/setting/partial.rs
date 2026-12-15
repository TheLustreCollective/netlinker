use super::{Owner, problem, reference};
use crate::{Error, family::Family, nest::Shape, reply::listed};
use netlinker_build::{resolve::Attr, spec::Strict};

pub(super) struct Partial<'b> {
    pub(super) path: &'b str,
    pub(super) op: &'b str,
    pub(super) set: String,
    pub(super) attribute: &'b str,
}

fn list(found: &Attr<'_, Strict>) -> bool {
    found.property(|x| x.multi_attr.as_ref()) == Some(&true)
        && !matches!(Shape::new(found), Some(Shape::Filler))
}

pub(super) fn partial<'b>(
    x: &Family<'_>,
    text: &'b str,
    (op, attribute): (&'b str, &'b str),
) -> Result<Partial<'b>, Error> {
    let dump = x
        .resolved
        .operation(op)
        .ok_or_else(|| reference(text, "operation", op))?
        .spec
        .dump
        .as_ref();

    let dumped = listed(
        dump.and_then(|x| x.reply.as_ref())
            .and_then(|x| x.attributes.as_ref()),
    )
    .ok_or_else(|| problem(text, "partial needs an operation with a dump reply"))?;

    let (set, found) = Owner::new(x, text, op)?.attribute(text, attribute)?;

    let last = dumped.last().is_some_and(|x| x == attribute);

    match (dumped.iter().any(|x| x == attribute), list(found), last) {
        (false, _, _) => Err(problem(
            text,
            "partial needs an attribute of the dump reply",
        )),
        (true, false, _) => Err(problem(text, "partial needs a `multi-attr` attribute")),
        (true, true, false) => Err(problem(
            text,
            "partial needs the last attribute of the dump reply",
        )),
        (true, true, true) => Ok(Partial {
            path: text,
            op,
            set: set.spec.name.clone(),
            attribute,
        }),
    }
}
