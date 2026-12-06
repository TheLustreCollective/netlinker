use crate::{
    Error,
    family::{Family, Prefix, flags, lower, unsupported, upper, values},
    text::{Doc, Ident, Quoted, unique},
};
use netlinker_build::spec::{Definition, DefinitionType, Literal, Scope};

struct Member<'s> {
    name: Ident,
    value: i64,
    doc: Option<Doc<'s>>,
}

struct Max {
    count: Ident,
    max: Ident,
}

impl Max {
    fn new(prefix: &Prefix, place: &str) -> Result<Self, Error> {
        let max = prefix.max(format!("the max of {place}"))?;

        Ok(Self {
            count: max.behind(format!("the count of {place}"), "__"),
            max,
        })
    }
}

struct Enum<'s> {
    name: Option<Ident>,
    doc: Option<Doc<'s>>,
    members: Vec<Member<'s>>,
    explicit: bool,
    max: Option<Max>,
}

#[derive(Clone, Copy)]
enum Detail {
    Header,
    Names,
}

impl Detail {
    fn doc<'s>(self, place: String, x: Option<&'s str>) -> Result<Option<Doc<'s>>, Error> {
        match self {
            Self::Header => x.map(|x| Doc::new(place, x)).transpose(),
            Self::Names => Ok(None),
        }
    }

    fn tag(self, place: &str, x: Option<String>) -> Result<Option<Ident>, Error> {
        match self {
            Self::Header => x
                .map(|x| Ident::new(place.to_owned(), lower(&x)))
                .transpose(),
            Self::Names => Ok(None),
        }
    }
}

const WIDTH: usize = 80;

fn columns(x: &str) -> usize {
    x.chars().fold(0, |n, c| match c {
        '\t' => (n / 8 + 1) * 8,
        _ => n + 1,
    })
}

fn wrap(open: &'static str, name: &Ident, close: &'static str, doc: &Doc<'_>) -> Vec<String> {
    let mut lines = vec![];
    let mut line = format!(" * {open}{name}{close}");

    for word in doc.words() {
        if columns(&line) + 1 + word.len() > WIDTH && !line.ends_with('\t') {
            lines.push(line);

            line = format!(" *\t{word}");
        } else {
            line.push(' ');
            line.push_str(&word);
        }
    }

    lines.push(line);

    lines
}

enum Value {
    Int(i64),
    Text(Quoted),
}

impl Value {
    fn text(&self) -> String {
        match self {
            Self::Int(x) => x.to_string(),
            Self::Text(x) => x.to_string(),
        }
    }
}

struct Define {
    name: Ident,
    value: Value,
}

enum Block<'s> {
    Defines(Vec<Define>),
    Enum(Enum<'s>),
}

impl Block<'_> {
    fn render(&self, kernel_doc: bool) -> Vec<String> {
        match self {
            Self::Defines(xs) => xs
                .iter()
                .map(|x| format!("#define {}\t{}", x.name, x.value.text()))
                .collect(),
            Self::Enum(x) => x.render(kernel_doc),
        }
    }

    fn names(&self) -> Vec<Ident> {
        match self {
            Self::Defines(xs) => xs.iter().map(|x| x.name.clone()).collect(),
            Self::Enum(x) => x.names(),
        }
    }

    fn tag(&self) -> Option<Ident> {
        match self {
            Self::Defines(_) => None,
            Self::Enum(x) => x.name.clone(),
        }
    }
}

impl Enum<'_> {
    fn names(&self) -> Vec<Ident> {
        let members = self.members.iter().map(|x| x.name.clone());

        let max = self
            .max
            .iter()
            .flat_map(|x| [x.count.clone(), x.max.clone()]);

        members.chain(max).collect()
    }

    fn kernel_doc(&self, name: &Ident) -> Vec<String> {
        let head = match &self.doc {
            Some(doc) => wrap("enum ", name, " -", doc),
            None => vec![format!(" * enum {name}")],
        };

        let members = self
            .members
            .iter()
            .filter_map(|x| x.doc.as_ref().map(|doc| wrap("@", &x.name, ":", doc)))
            .flatten();

        ["/**".to_owned()]
            .into_iter()
            .chain(head)
            .chain(members)
            .chain([" */".to_owned()])
            .collect()
    }

    fn render(&self, kernel_doc: bool) -> Vec<String> {
        let doc = match (&self.name, kernel_doc) {
            (Some(name), true) => self.kernel_doc(name),
            _ => vec![],
        };

        let open = match &self.name {
            Some(name) => format!("enum {name} {{"),
            None => "enum {".to_owned(),
        };

        let members = self.members.iter().scan(0, |expected, x| {
            let line = match self.explicit || x.value != *expected {
                true => format!("\t{} = {},", x.name, x.value),
                false => format!("\t{},", x.name),
            };

            *expected = x.value.saturating_add(1);

            Some(line)
        });

        let max = self.max.iter().flat_map(|x| {
            [
                String::new(),
                format!("\t{},", x.count),
                format!("\t{} = ({} - 1)", x.max, x.count),
            ]
        });

        doc.into_iter()
            .chain([open])
            .chain(members)
            .chain(max)
            .chain(["};".to_owned()])
            .collect()
    }
}

fn int(place: impl Fn() -> String, what: &'static str, value: i64) -> Result<i64, Error> {
    match i32::try_from(value) {
        Ok(_) => Ok(value),
        Err(_) => Err(Error::Range {
            place: place(),
            what,
            value,
            min: i64::from(i32::MIN),
            max: i64::from(i32::MAX),
        }),
    }
}

fn definition<'s>(x: &Family<'s>, d: &'s Definition) -> Result<Block<'s>, Error> {
    let place = || format!("definition `{}`", d.name);

    if d.header.is_some() {
        return Err(unsupported(place(), "a definition with a `header`"));
    }

    if matches!(d.scope, Some(Scope::Kernel | Scope::User)) {
        return Err(unsupported(place(), "a definition out of the uAPI scope"));
    }

    let name = format!("{}_{}", x.upper(), upper(&d.name));

    let render_max = d.render_max == Some(true);

    let (members, explicit, max) = match d.r#type {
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
                .map(|(entry, value)| Ok((entry, int(place, "an entry value", value)?)))
                .collect::<Result<Vec<_>, Error>>()?,
            false,
            render_max
                .then(|| Max::new(&Prefix::new(format!("{name}_")), &place()))
                .transpose()?,
        ),
        DefinitionType::Flags => (flags(d)?, true, None),
        DefinitionType::Struct => return Err(unsupported(place(), "a `struct`")),
    };

    if members.is_empty() && max.is_none() {
        return Err(unsupported(place(), "an enum with no entries"));
    }

    if max.is_some()
        && let Some((_, last)) = members.last()
    {
        int(
            place,
            "the count after the last entry",
            last.saturating_add(1),
        )?;
    }

    Ok(Block::Enum(Enum {
        name: Some(Ident::new(
            place(),
            lower(&format!("{}-{}", x.spec().name, d.name)),
        )?),
        doc: d.doc.as_deref().map(|x| Doc::new(place(), x)).transpose()?,
        members: members
            .into_iter()
            .map(|(entry, value)| {
                let place = format!("entry `{}.{}`", d.name, entry.name);

                Ok(Member {
                    name: Ident::new(place.clone(), format!("{name}_{}", upper(&entry.name)))?,
                    value,
                    doc: entry
                        .doc
                        .as_deref()
                        .map(|x| Doc::new(place, x))
                        .transpose()?,
                })
            })
            .collect::<Result<_, Error>>()?,
        explicit,
        max,
    }))
}

fn sets<'s>(x: &'s Family<'s>, detail: Detail) -> impl Iterator<Item = Result<Enum<'s>, Error>> {
    x.resolved
        .sets()
        .filter(|set| set.spec.subset_of.is_none())
        .map(move |set| {
            let prefix = x.prefix(set.spec);
            let place = format!("attribute set `{}`", set.spec.name);

            Ok(Enum {
                name: detail.tag(&place, set.spec.enum_name.clone().flatten())?,
                doc: detail.doc(place.clone(), set.spec.doc.as_deref())?,
                members: set
                    .attributes()
                    .map(|a| {
                        let place = format!("attribute `{}.{}`", set.spec.name, a.spec.name);

                        Ok(Member {
                            name: prefix.name(place.clone(), &a.spec.name)?,
                            value: i64::from(a.value),
                            doc: detail.doc(place, a.spec.doc.as_deref())?,
                        })
                    })
                    .collect::<Result<_, Error>>()?,
                explicit: false,
                max: Some(Max::new(&prefix, &place)?),
            })
        })
}

fn commands<'s>(x: &'s Family<'s>, detail: Detail) -> Result<Enum<'s>, Error> {
    let ops = &x.spec().operations;

    let place = || "operations".to_owned();

    if ops.async_prefix.is_some() || ops.async_enum.is_some() {
        return Err(unsupported(place(), "a separate enum for notifications"));
    }

    let prefix = x.commands();
    let place = "the operations";

    Ok(Enum {
        name: detail.tag(place, ops.enum_name.clone().flatten())?,
        doc: None,
        members: x
            .resolved
            .operations()
            .map(|op| {
                let place = || format!("operation `{}`", op.spec.name);

                let value = op
                    .request
                    .ok_or_else(|| unsupported(place(), "an operation with no request number"))?;

                Ok(Member {
                    name: prefix.name(place(), &op.spec.name)?,
                    value: i64::from(value),
                    doc: detail.doc(place(), Some(&op.spec.doc))?,
                })
            })
            .collect::<Result<_, Error>>()?,
        explicit: false,
        max: Some(Max::new(&prefix, place)?),
    })
}

struct Header<'s> {
    guard: Ident,
    head: Block<'s>,
    definitions: Vec<Block<'s>>,
    enums: Vec<Enum<'s>>,
}

impl Header<'_> {
    fn names(&self) -> Vec<Ident> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.definitions.iter().flat_map(Block::names))
            .collect()
    }
}

fn header<'s>(x: &'s Family<'s>) -> Result<Header<'s>, Error> {
    let family = x.upper();
    let place = || format!("the family `{}`", x.spec().name);

    let head = Block::Defines(vec![
        Define {
            name: Ident::new(place(), format!("{family}_FAMILY_NAME"))?,
            value: Value::Text(Quoted::new("the spec".to_owned(), &x.spec().name)?),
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

    let guard = format!("the include guard of `{}`", x.header);

    let header = Header {
        guard: Ident::new(guard.clone(), format!("UAPI_{}", x.header.guard()))?.behind(guard, "_"),
        head,
        definitions,
        enums: sets.into_iter().chain([commands]).collect(),
    };

    unique(
        [header.guard.clone()]
            .into_iter()
            .chain(header.head.names())
            .chain(header.definitions.iter().flat_map(Block::names))
            .chain(header.enums.iter().flat_map(Enum::names)),
    )?;

    unique(
        header
            .definitions
            .iter()
            .filter_map(Block::tag)
            .chain(header.enums.iter().filter_map(|x| x.name.clone())),
    )?;

    Ok(header)
}

pub(crate) fn enums(x: &Family<'_>) -> Result<Vec<Ident>, Error> {
    let commands = commands(x, Detail::Names)?;
    let sets = sets(x, Detail::Names).collect::<Result<Vec<_>, Error>>()?;

    let names: Vec<_> = sets
        .iter()
        .chain([&commands])
        .flat_map(Enum::names)
        .collect();

    unique(names.clone())?;

    Ok(names)
}

pub(crate) fn names(x: &Family<'_>) -> Result<Vec<Ident>, Error> {
    header(x).map(|x| x.names())
}

pub(crate) fn render(x: &Family<'_>, kernel_doc: bool) -> Result<String, Error> {
    let header = header(x)?;

    Ok(x.file(
        &header.guard,
        [&header.head]
            .into_iter()
            .chain(&header.definitions)
            .map(|block| block.render(kernel_doc))
            .chain(header.enums.iter().map(|x| x.render(kernel_doc))),
    ))
}
