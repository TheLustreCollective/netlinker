use crate::{
    Error,
    family::{self, Bounds, Family, Prefix, flags, lower, unsupported, upper, values},
    place::Place,
    print::TAB,
    text::{Doc, Ident, Names, Quoted, unique},
};
use genco::{lang::c, prelude::*};
use netlinker_build::{
    resolve::Attr,
    spec::{Definition, DefinitionType, Entry, Literal, Scope, Strict},
};

pub(crate) struct Member<'s> {
    pub(crate) name: Ident,
    pub(crate) entry: &'s str,
    pub(crate) value: i64,
    doc: Option<Doc<'s>>,
}

struct Max {
    count: Ident,
    max: Ident,
}

impl Max {
    fn new(prefix: &Prefix, place: &Place) -> Result<Self, Error> {
        Ok(Self {
            max: prefix.max(Place::Max(Box::new(place.clone())))?,
            count: prefix.count(Place::Count(Box::new(place.clone())))?,
        })
    }
}

struct Enum<'s> {
    name: Option<Ident>,
    doc: Option<Doc<'s>>,
    members: Vec<Member<'s>>,
    kind: Kind,
}

enum Kind {
    Flags,
    Counted(Option<Max>),
}

impl Kind {
    const fn max(&self) -> Option<&Max> {
        match self {
            Self::Flags => None,
            Self::Counted(x) => x.as_ref(),
        }
    }
}

#[derive(Clone, Copy)]
enum Detail {
    Header,
    Names,
}

impl Detail {
    fn doc<'s>(self, place: Place, x: Option<&'s str>) -> Result<Option<Doc<'s>>, Error> {
        match self {
            Self::Header => x.map(|x| Doc::new(place, x)).transpose(),
            Self::Names => Ok(None),
        }
    }

    fn tag(self, place: &Place, x: Option<String>) -> Result<Option<Ident>, Error> {
        match self {
            Self::Header => x.map(|x| Ident::new(place.clone(), lower(&x))).transpose(),
            Self::Names => Ok(None),
        }
    }
}

enum Value {
    Int(i64),
    Text(Quoted),
}

impl FormatInto<C> for &Value {
    fn format_into(self, tokens: &mut c::Tokens) {
        match self {
            Value::Int(x) => tokens.append(*x),
            Value::Text(x) => tokens.append(x),
        }
    }
}

struct Define {
    name: Ident,
    value: Value,
}

impl Names for Define {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}

enum Block<'s> {
    Defines(Vec<Define>),
    Enum(Box<Enum<'s>>),
}

impl Block<'_> {
    fn render(&self, kernel_doc: bool) -> c::Tokens {
        match self {
            Self::Defines(xs) => quote! {
                $(for x in xs join ($['\r']) => #define $(&x.name)$TAB$(&x.value))
            },
            Self::Enum(x) => x.render(kernel_doc),
        }
    }

    fn tag(&self) -> Option<Ident> {
        match self {
            Self::Defines(_) => None,
            Self::Enum(x) => x.name.clone(),
        }
    }
}

impl Names for Block<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        match self {
            Self::Defines(xs) => xs.iter().flat_map(Names::names).collect::<Vec<_>>(),
            Self::Enum(x) => x.names().collect(),
        }
        .into_iter()
    }
}

impl Names for Enum<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        let members = self.members.iter().map(|x| x.name.clone());

        let max = self
            .kind
            .max()
            .into_iter()
            .flat_map(|x| [x.count.clone(), x.max.clone()]);

        members.chain(max)
    }
}

impl Enum<'_> {
    fn kernel_doc(&self, name: &Ident) -> c::Tokens {
        let head = match &self.doc {
            Some(doc) => doc.wrap("enum ", name, " -"),
            None => Doc::EMPTY.wrap("enum ", name, ""),
        };

        let members = self
            .members
            .iter()
            .filter_map(|x| x.doc.as_ref().map(|doc| doc.wrap("@", &x.name, ":")))
            .flatten();

        let lines = head.into_iter().chain(members);

        quote! {
            $("/**")
            $(for line in lines join ($['\r']) => $(&line))
            $(" */")
        }
    }

    fn render(&self, kernel_doc: bool) -> c::Tokens {
        let doc = match (&self.name, kernel_doc) {
            (Some(name), true) => Some(self.kernel_doc(name)),
            _ => None,
        };

        let explicit = matches!(self.kind, Kind::Flags);

        let members = self.members.iter().scan(0, |expected, x| {
            let value = (explicit || x.value != *expected).then_some(x.value);

            *expected = x.value.saturating_add(1);

            Some((&x.name, value))
        });

        quote! {
            $doc
            enum $(self.name.as_ref()) {
                $(for (name, value) in members join ($['\r']) => $(match value {
                    Some(value) => $name = $value,
                    None => $name,
                }),)
                $(if let Some(x) = self.kind.max() =>
                    $['\n']
                    $(&x.count),
                    $(&x.max) = ($(&x.count) - 1)
                )
            };
        }
    }
}

const INT: Bounds = Bounds {
    min: i32::MIN as i128,
    max: i32::MAX as i128,
};

pub(crate) const fn foreign(d: &Definition) -> Option<&'static str> {
    match (&d.header, d.scope) {
        (Some(_), _) => Some("a definition with a `header`"),
        (None, Some(Scope::Kernel | Scope::User)) => Some("a definition out of the uAPI scope"),
        (None, _) => None,
    }
}

fn prefix(x: &Family<'_>, d: &Definition) -> String {
    format!("{}_{}", x.upper(), upper(&d.name))
}

pub(crate) fn member(x: &Family<'_>, d: &Definition, entry: &Entry) -> Result<Ident, Error> {
    Ident::new(
        Place::Entry(d.name.clone(), entry.name.clone()),
        format!("{}_{}", prefix(x, d), upper(&entry.name)),
    )
}

fn tag(x: &Family<'_>, d: &Definition) -> Result<Ident, Error> {
    Ident::new(
        Place::Definition(d.name.clone()),
        lower(&format!("{}-{}", x.spec().name, d.name)),
    )
}

pub(crate) fn named(x: &Family<'_>, a: &Attr<'_, Strict>) -> Result<Option<Ident>, Error> {
    let flags = a.property(|x| x.enum_as_flags.as_ref()) == Some(&true);

    a.property(|x| x.r#enum.as_ref())
        .and_then(|name| x.resolved.definition(name))
        .filter(|d| d.r#type == DefinitionType::Enum && !flags && foreign(d).is_none())
        .map(|d| tag(x, d))
        .transpose()
}

fn definition<'s>(x: &Family<'s>, d: &'s Definition) -> Result<Block<'s>, Error> {
    let place = || Place::Definition(d.name.clone());

    if let Some(construct) = foreign(d) {
        return Err(unsupported(place(), construct));
    }

    let name = prefix(x, d);

    let render_max = d.render_max == Some(true);

    let (members, kind) = match d.r#type {
        DefinitionType::Const => {
            let value = match &d.value {
                Some(Literal::Int(v)) => Value::Int(*v),
                Some(Literal::Name(v)) => Value::Text(Quoted::new(place(), v)?),
                None => return Err(unsupported(place(), "a `const` with no `value`")),
            };

            return Ok(Block::Defines(vec![Define {
                name: Ident::new(place(), name)?,
                value,
            }]));
        }
        DefinitionType::Flags if render_max => {
            return Err(unsupported(place(), "`render-max` on flags"));
        }
        DefinitionType::Enum => (
            values(d)?
                .into_iter()
                .map(|(entry, value)| Ok((entry, INT.check(place(), "an entry value", value)?)))
                .collect::<Result<Vec<_>, Error>>()?,
            Kind::Counted(
                render_max
                    .then(|| Max::new(&Prefix::new(format!("{name}_")), &place()))
                    .transpose()?,
            ),
        ),
        DefinitionType::Flags => (flags(d)?, Kind::Flags),
        DefinitionType::Struct => return Err(unsupported(place(), "a `struct`")),
    };

    let max = kind.max();

    if members.is_empty() && max.is_none() {
        return Err(unsupported(place(), "an enum with no entries"));
    }

    if max.is_some()
        && let Some((_, last)) = members.last()
    {
        INT.check(
            place(),
            "the count after the last entry",
            last.saturating_add(1),
        )?;
    }

    Ok(Block::Enum(Box::new(Enum {
        name: Some(tag(x, d)?),
        doc: d.doc.as_deref().map(|x| Doc::new(place(), x)).transpose()?,
        members: members
            .into_iter()
            .map(|(entry, value)| {
                let place = Place::Entry(d.name.clone(), entry.name.clone());

                Ok(Member {
                    name: member(x, d, entry)?,
                    entry: &entry.name,
                    value,
                    doc: entry
                        .doc
                        .as_deref()
                        .map(|x| Doc::new(place, x))
                        .transpose()?,
                })
            })
            .collect::<Result<_, Error>>()?,
        kind,
    })))
}

fn sets<'s>(x: &'s Family<'s>, detail: Detail) -> impl Iterator<Item = Result<Enum<'s>, Error>> {
    x.resolved
        .sets()
        .filter(|set| set.spec.subset_of.is_none())
        .map(move |set| {
            let prefix = x.prefix(set.spec);
            let place = Place::Set(set.spec.name.clone());

            Ok(Enum {
                name: detail.tag(&place, set.spec.enum_name.clone().flatten())?,
                doc: detail.doc(place.clone(), set.spec.doc.as_deref())?,
                members: set
                    .attributes()
                    .map(|a| {
                        let place = Place::Attribute(set.spec.name.clone(), a.spec.name.clone());

                        Ok(Member {
                            name: prefix.name(place.clone(), &a.spec.name)?,
                            entry: &a.spec.name,
                            value: i64::from(a.value),
                            doc: detail.doc(place, a.spec.doc.as_deref())?,
                        })
                    })
                    .collect::<Result<_, Error>>()?,
                kind: Kind::Counted(Some(Max::new(&prefix, &place)?)),
            })
        })
}

fn commands<'s>(x: &'s Family<'s>, detail: Detail) -> Result<Enum<'s>, Error> {
    let ops = &x.spec().operations;

    if ops.async_prefix.is_some() || ops.async_enum.is_some() {
        return Err(unsupported(
            Place::Operations,
            "a separate enum for notifications",
        ));
    }

    let prefix = x.commands();

    Ok(Enum {
        name: detail.tag(&Place::Operations, ops.enum_name.clone().flatten())?,
        doc: None,
        members: x
            .resolved
            .operations()
            .map(|op| {
                let place = || Place::Operation(op.spec.name.clone());

                let value = op
                    .request
                    .ok_or_else(|| unsupported(place(), "an operation with no request number"))?;

                Ok(Member {
                    name: prefix.name(place(), &op.spec.name)?,
                    entry: &op.spec.name,
                    value: i64::from(value),
                    doc: detail.doc(place(), Some(&op.spec.doc))?,
                })
            })
            .collect::<Result<_, Error>>()?,
        kind: Kind::Counted(Some(Max::new(&prefix, &Place::Operations)?)),
    })
}

pub(crate) struct Header<'s> {
    kernel_doc: bool,
    guard: Ident,
    head: Block<'s>,
    definitions: Vec<Block<'s>>,
    enums: Vec<Enum<'s>>,
}

impl Names for Header<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.head.names())
            .chain(self.definitions.iter().flat_map(Names::names))
            .chain(self.enums.iter().flat_map(Names::names))
    }
}

impl<'s> Header<'s> {
    pub(crate) fn enums(&self) -> impl Iterator<Item = (&Ident, &[Member<'s>])> {
        self.definitions.iter().filter_map(|x| match x {
            Block::Enum(x) => match (&x.name, &x.kind) {
                (Some(name), Kind::Counted(_)) => Some((name, x.members.as_slice())),
                (None, _) | (_, Kind::Flags) => None,
            },
            Block::Defines(_) => None,
        })
    }

    pub(crate) fn tags(&self) -> impl Iterator<Item = Ident> {
        self.definitions
            .iter()
            .filter_map(Block::tag)
            .chain(self.enums.iter().filter_map(|x| x.name.clone()))
    }
}

impl family::Header for Header<'_> {
    fn guard(&self) -> &Ident {
        &self.guard
    }

    fn body(&self) -> Result<Vec<c::Tokens>, Error> {
        Ok([&self.head]
            .into_iter()
            .chain(&self.definitions)
            .map(|block| block.render(self.kernel_doc))
            .chain(self.enums.iter().map(|x| x.render(self.kernel_doc)))
            .collect())
    }
}

pub(crate) fn header<'s>(x: &'s Family<'s>, kernel_doc: bool) -> Result<Header<'s>, Error> {
    let family = x.upper();
    let place = || Place::Family(x.spec().name.clone());

    let head = Block::Defines(vec![
        Define {
            name: Ident::new(place(), format!("{family}_FAMILY_NAME"))?,
            value: Value::Text(Quoted::new(Place::Spec, &x.spec().name)?),
        },
        Define {
            name: Ident::new(place(), format!("{family}_FAMILY_VERSION"))?,
            value: Value::Int(1),
        },
    ]);

    let definitions = x
        .spec()
        .definitions
        .iter()
        .flatten()
        .map(|d| definition(x, d))
        .collect::<Result<Vec<_>, Error>>()?;

    let commands = commands(x, Detail::Header)?;
    let sets = sets(x, Detail::Header).collect::<Result<Vec<_>, Error>>()?;

    let header = Header {
        kernel_doc,
        guard: Family::guard(
            Place::UapiGuard(x.header.to_string()),
            format!("UAPI_{}", x.header.guard()),
        )?,
        head,
        definitions,
        enums: sets.into_iter().chain([commands]).collect(),
    };

    unique(header.names().chain(header.tags()))?;

    Ok(header)
}

pub(crate) fn enums(x: &Family<'_>) -> Result<Vec<Ident>, Error> {
    let commands = commands(x, Detail::Names)?;
    let sets = sets(x, Detail::Names).collect::<Result<Vec<_>, Error>>()?;

    let names: Vec<_> = sets
        .iter()
        .chain([&commands])
        .flat_map(Names::names)
        .collect();

    unique(names.clone())?;

    Ok(names)
}

pub(crate) fn render(x: &Family<'_>, kernel_doc: bool) -> Result<String, Error> {
    x.file(&header(x, kernel_doc)?)
}
