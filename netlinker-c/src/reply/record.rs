use crate::{
    Error,
    family::{Family, upper},
    place::Place,
    reply::{
        field::Field,
        setting::{Fill, Mark, Settings},
        values::Values,
    },
    text::{Ident, Names, unique},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::Strict,
};
use std::collections::BTreeSet;

const PRESENT: &str = "present";
const KIND: &str = "kind";

enum Body {
    Plain(Vec<Field>),
    Partial {
        fields: Vec<Field>,
        list: Box<Field>,
        put: Ident,
    },
    Choice {
        kind: Ident,
        variants: Vec<(Ident, Field)>,
    },
}

pub(super) enum Part {
    Record(Box<Record>),
    Values(Box<Values>),
}

pub(super) struct Record {
    set: String,
    tag: Ident,
    put: Ident,
    nest: Option<Ident>,
    values: Option<Values>,
    body: Body,
}

fn fields<'a, 's: 'a>(
    x: &Family<'s>,
    (tag, set): (&Ident, &Set<'s, Strict>),
    attributes: impl IntoIterator<Item = &'a Attr<'s, Strict>>,
    mark: impl Fn(&str) -> Mark,
) -> Result<Vec<Field>, Error> {
    let mut out = vec![];

    for a in attributes {
        if let Some(field) = Field::new(x, (set, a), mark(&a.spec.name), tag)? {
            out.push(field);
        }
    }

    match out.is_empty() {
        true => Err(Error::EmptyReply {
            set: set.spec.name.clone(),
        }),
        false => Ok(out),
    }
}

fn spare(place: Place, fixed: &str, fields: &[&Field]) -> Result<(), Error> {
    unique(
        [Ident::new(place, fixed.to_owned())?]
            .into_iter()
            .chain(fields.iter().map(|x| x.name.clone())),
    )
}

impl Record {
    pub(super) fn nested<'s>(
        x: &Family<'s>,
        settings: &Settings<'_>,
        tag: Ident,
        set: &Set<'s, Strict>,
    ) -> Result<Self, Error> {
        let name = &set.spec.name;
        let fields = fields(x, (&tag, set), set.attributes(), |a| {
            settings.nested(name, a)
        })?;

        let values = settings
            .values(name)
            .map(|path| Values::new(path, (name, &tag), &fields, settings.one_of(name)))
            .transpose()?;

        let body = match settings.one_of(name) {
            true => {
                let place = Place::Kind(name.clone());

                spare(place.clone(), KIND, &fields.iter().collect::<Vec<_>>())?;

                Body::Choice {
                    kind: tag.between("", "_kind"),
                    variants: fields
                        .into_iter()
                        .map(|f| {
                            let variant = Ident::new(
                                f.name.place().clone(),
                                upper(&format!("{tag}_{}", f.name)),
                            )?;

                            Ok((variant, f))
                        })
                        .collect::<Result<_, Error>>()?,
                }
            }
            false => Body::Plain(fields),
        };

        Ok(Self {
            set: name.clone(),
            put: tag.between("", "_put"),
            nest: Some(tag.between("", "_nest")),
            values,
            tag,
            body,
        })
    }

    pub(super) fn operation<'a, 's: 'a>(
        x: &Family<'s>,
        settings: &Settings<'_>,
        (op, tag): (&str, Ident),
        (set, fill): (&Set<'s, Strict>, Fill),
        attributes: impl IntoIterator<Item = &'a Attr<'s, Strict>>,
    ) -> Result<Self, Error> {
        let name = &set.spec.name;
        let mut fields = fields(x, (&tag, set), attributes, |a| settings.reply(op, name, a))?;

        let body = match (fill, fields.pop()) {
            (Fill::Partial, Some(list)) => Body::Partial {
                fields,
                list: Box::new(list),
                put: tag.between("", "_put_partial"),
            },
            (Fill::Whole | Fill::Partial, list) => {
                Body::Plain(fields.into_iter().chain(list).collect())
            }
        };

        Ok(Self {
            set: name.clone(),
            put: tag.between("", "_put"),
            nest: None,
            values: None,
            tag,
            body,
        })
    }

    pub(super) fn part(self, nested: &BTreeSet<String>) -> Part {
        match (self.values, nested.contains(&self.tag.to_string())) {
            (Some(values), false) => Part::Values(Box::new(values)),
            (values, _) => Part::Record(Box::new(Self { values, ..self })),
        }
    }

    pub(super) fn nests(&self) -> impl Iterator<Item = String> {
        self.fields()
            .filter_map(Field::nests)
            .map(ToString::to_string)
    }

    fn tags(&self) -> impl Iterator<Item = Ident> {
        let kind = match &self.body {
            Body::Choice { kind, .. } => Some(kind.clone()),
            Body::Plain(_) | Body::Partial { .. } => None,
        };

        [self.tag.clone()].into_iter().chain(kind)
    }

    fn fields(&self) -> impl Iterator<Item = &Field> {
        let (plain, list, choice) = match &self.body {
            Body::Plain(xs) => (xs.as_slice(), None, None),
            Body::Partial { fields, list, .. } => (fields.as_slice(), Some(list.as_ref()), None),
            Body::Choice { variants, .. } => (&[][..], None, Some(variants)),
        };

        plain
            .iter()
            .chain(list)
            .chain(choice.into_iter().flatten().map(|(_, f)| f))
    }

    fn declare(&self) -> Result<c::Tokens, Error> {
        let tag = &self.tag;

        Ok(match &self.body {
            Body::Plain(_) | Body::Partial { .. } => {
                let fields: Vec<&Field> = self.fields().collect();
                let present: Vec<&Field> = fields.iter().copied().filter(|x| x.present()).collect();

                let presence = match present.is_empty() {
                    true => None,
                    false => {
                        spare(Place::Presence(self.set.clone()), PRESENT, &present)?;

                        Some(quote! {
                            struct {
                                $(for x in &present join ($['\r']) => unsigned int $(&x.name) : 1;)
                            } $PRESENT;
                        })
                    }
                };

                quote! {
                    struct $tag {
                        $presence
                        $(for x in fields join ($['\r']) => $(x.declare()))
                    };
                }
            }
            Body::Choice { kind, variants } => quote! {
                enum $kind {
                    $(for (i, (variant, _)) in variants.iter().enumerate() join ($['\r']) => $(match i {
                        0 => $variant = 1,
                        _ => $variant,
                    }),)
                };

                struct $tag {
                    enum $kind $KIND;
                    union {
                        $(for (_, x) in variants join ($['\r']) => $(x.declare()))
                    };
                };
            },
        })
    }

    fn put(&self) -> c::Tokens {
        let body = match &self.body {
            Body::Plain(_) | Body::Partial { .. } => quote! {
                int err;

                $(for x in self.fields() join ($['\n']) => $(x.statement()))

                return 0;
            },
            Body::Choice { variants, .. } => quote! {
                switch (x->$KIND) {
                $(for (variant, x) in variants join ($['\r']) =>
                case $variant:
                    return $(x.required(&quote!(x->$(&x.name))));)
                }

                return -EINVAL;
            },
        };

        quote! {
            static inline int $(&self.put)(struct sk_buff *msg, const struct $(&self.tag) *x)
            {
                $body
            }
        }
    }

    fn partial(&self) -> Option<c::Tokens> {
        let Body::Partial { fields, list, put } = &self.body else {
            return None;
        };

        Some(quote! {
            static inline int $put(struct sk_buff *msg, const struct $(&self.tag) *x)
            {
                unsigned int start;
                int err;

                $(for x in fields => $(x.statement())$['\n'])
                start = msg->len;

                $(list.partial())

                return 0;
            }
        })
    }

    fn nest(&self) -> Option<c::Tokens> {
        let nest = self.nest.as_ref()?;

        Some(quote! {
            static inline int $nest(struct sk_buff *msg, int type, const struct $(&self.tag) *x)
            {
                struct nlattr *nest = nla_nest_start(msg, type);
                int err;

                if (!nest)
                    return -EMSGSIZE;

                err = $(&self.put)(msg, x);

                if (err < 0) {
                    nla_nest_cancel(msg, nest);

                    return err;
                }

                nla_nest_end(msg, nest);

                return 0;
            }
        })
    }

    fn render(&self) -> Result<c::Tokens, Error> {
        let before = self.fields().filter_map(|x| x.before());

        Ok(quote! {
            $(self.declare()?)

            $(for x in before => $x$['\n'])
            $(self.put())
            $(if let Some(partial) = self.partial() => $['\n']$partial)
            $(if let Some(nest) = self.nest() => $['\n']$nest)
            $(if let Some(values) = &self.values => $['\n']$(values.render()))
        })
    }
}

impl Names for Record {
    fn names(&self) -> impl Iterator<Item = Ident> {
        let variants = match &self.body {
            Body::Choice { variants, .. } => variants.iter().map(|(v, _)| v.clone()).collect(),
            Body::Plain(_) | Body::Partial { .. } => vec![],
        };

        let partial = match &self.body {
            Body::Partial { put, .. } => Some(put.clone()),
            Body::Plain(_) | Body::Choice { .. } => None,
        };

        [self.put.clone()]
            .into_iter()
            .chain(partial)
            .chain(self.nest.clone())
            .chain(variants)
            .chain(self.fields().filter_map(Field::walker).cloned())
            .chain(self.values.iter().flat_map(Values::names))
    }
}

impl Part {
    pub(super) fn tags(&self) -> impl Iterator<Item = Ident> {
        let record = match self {
            Self::Record(x) => Some(x.tags()),
            Self::Values(_) => None,
        };

        record.into_iter().flatten()
    }

    pub(super) fn fields(&self) -> impl Iterator<Item = &Field> {
        let record = match self {
            Self::Record(x) => Some(x.fields()),
            Self::Values(_) => None,
        };

        record.into_iter().flatten()
    }

    pub(super) fn render(&self) -> Result<c::Tokens, Error> {
        match self {
            Self::Record(x) => x.render(),
            Self::Values(x) => Ok(x.render()),
        }
    }
}

impl Names for Part {
    fn names(&self) -> impl Iterator<Item = Ident> {
        let (record, values) = match self {
            Self::Record(x) => (Some(x.names()), None),
            Self::Values(x) => (None, Some(x.names())),
        };

        record
            .into_iter()
            .flatten()
            .chain(values.into_iter().flatten())
    }
}
