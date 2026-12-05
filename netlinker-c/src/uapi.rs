use crate::{
    Error,
    family::{
        Family, Name, Prefix, comment, flags, guard, lower, printable, text, unique, unsupported,
        upper, values,
    },
};
use netlinker_build::spec::{Definition, DefinitionType, Literal, Scope};

struct Member<'s> {
    name: Name,
    value: i64,
    doc: Option<&'s str>,
}

struct Enum<'s> {
    place: String,
    name: Option<String>,
    doc: Option<&'s str>,
    members: Vec<Member<'s>>,
    explicit: bool,
    max: Option<Prefix>,
}

const WIDTH: usize = 80;

fn columns(x: &str) -> usize {
    x.chars().fold(0, |n, c| match c {
        '\t' => (n / 8 + 1) * 8,
        _ => n + 1,
    })
}

fn wrap(head: String, doc: &str) -> Vec<String> {
    let mut lines = vec![];
    let mut line = format!(" * {head}");

    for word in doc.split_whitespace().map(comment) {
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

struct Define {
    name: Name,
    value: String,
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
                .map(|x| format!("#define {}\t{}", x.name.c, x.value))
                .collect(),
            Self::Enum(x) => x.render(kernel_doc),
        }
    }

    fn names(&self) -> Vec<Name> {
        match self {
            Self::Defines(xs) => xs.iter().map(|x| x.name.clone()).collect(),
            Self::Enum(x) => x.names(),
        }
    }

    fn tag(&self) -> Option<Name> {
        match self {
            Self::Defines(_) => None,
            Self::Enum(x) => x.name.as_ref().map(|c| Name {
                place: x.place.clone(),
                c: c.clone(),
            }),
        }
    }
}

impl Enum<'_> {
    fn names(&self) -> Vec<Name> {
        let members = self.members.iter().map(|x| x.name.clone());

        let max = self.max.iter().flat_map(|x| {
            [
                Name {
                    place: format!("the count of {}", self.place),
                    c: x.count(),
                },
                Name {
                    place: format!("the max of {}", self.place),
                    c: x.max(),
                },
            ]
        });

        members.chain(max).collect()
    }

    fn kernel_doc(&self, name: &str) -> Vec<String> {
        let head = match self.doc {
            Some(doc) => wrap(format!("enum {name} -"), doc),
            None => vec![format!(" * enum {name}")],
        };

        let members = self
            .members
            .iter()
            .filter_map(|x| x.doc.map(|doc| wrap(format!("@{}:", x.name.c), doc)))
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
                true => format!("\t{} = {},", x.name.c, x.value),
                false => format!("\t{},", x.name.c),
            };

            *expected = x.value.saturating_add(1);

            Some(line)
        });

        let max = self.max.iter().flat_map(|x| {
            [
                String::new(),
                format!("\t{},", x.count()),
                format!("\t{} = ({} - 1)", x.max(), x.count()),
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

fn quoted(place: impl Fn() -> String, x: &str) -> Result<String, Error> {
    printable(place, "a control character in a string", x)?;

    let body: String = x
        .chars()
        .flat_map(|c| match c {
            '"' | '\\' | '?' => vec!['\\', c],
            _ => vec![c],
        })
        .collect();

    Ok(format!("\"{body}\""))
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
                Some(Literal::Int(v)) => v.to_string(),
                Some(Literal::Name(v)) => quoted(place, v)?,
                None => return Err(unsupported(place(), "a `const` with no `value`")),
            };

            return Ok(Block::Defines(vec![Define {
                name: Name {
                    place: place(),
                    c: name,
                },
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
            render_max.then(|| Prefix::new(format!("{name}_"))),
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
        place: place(),
        name: Some(lower(&format!("{}-{}", x.spec().name, d.name))),
        doc: d.doc.as_deref(),
        members: members
            .into_iter()
            .map(|(entry, value)| Member {
                name: Name {
                    place: format!("entry `{}.{}`", d.name, entry.name),
                    c: format!("{name}_{}", upper(&entry.name)),
                },
                value,
                doc: entry.doc.as_deref(),
            })
            .collect(),
        explicit,
        max,
    }))
}

fn sets<'s>(x: &'s Family<'s>) -> impl Iterator<Item = Enum<'s>> {
    x.resolved
        .sets()
        .filter(|set| set.spec.subset_of.is_none())
        .map(|set| {
            let prefix = x.prefix(set.spec);

            Enum {
                place: format!("attribute set `{}`", set.spec.name),
                name: set.spec.enum_name.clone().flatten().map(|x| lower(&x)),
                doc: set.spec.doc.as_deref(),
                members: set
                    .attributes()
                    .map(|a| Member {
                        name: Name {
                            place: format!("attribute `{}.{}`", set.spec.name, a.spec.name),
                            c: prefix.name(&a.spec.name),
                        },
                        value: i64::from(a.value),
                        doc: a.spec.doc.as_deref(),
                    })
                    .collect(),
                explicit: false,
                max: Some(prefix),
            }
        })
}

fn commands<'s>(x: &'s Family<'s>) -> Result<Enum<'s>, Error> {
    let ops = &x.spec().operations;

    let place = || "operations".to_owned();

    if ops.async_prefix.is_some() || ops.async_enum.is_some() {
        return Err(unsupported(place(), "a separate enum for notifications"));
    }

    let prefix = x.commands();

    Ok(Enum {
        place: "the operations".to_owned(),
        name: ops.enum_name.clone().flatten().map(|x| lower(&x)),
        doc: None,
        members: x
            .resolved
            .operations()
            .map(|op| {
                let value = op.request.ok_or_else(|| {
                    unsupported(
                        format!("operation `{}`", op.spec.name),
                        "an operation with no request number",
                    )
                })?;

                Ok(Member {
                    name: Name {
                        place: format!("operation `{}`", op.spec.name),
                        c: prefix.name(&op.spec.name),
                    },
                    value: i64::from(value),
                    doc: Some(&op.spec.doc),
                })
            })
            .collect::<Result<_, Error>>()?,
        explicit: false,
        max: Some(prefix),
    })
}

struct Header<'s> {
    guard: Name,
    blocks: Vec<Block<'s>>,
}

impl Header<'_> {
    fn names(&self) -> Vec<Name> {
        [self.guard.clone()]
            .into_iter()
            .chain(self.blocks.iter().flat_map(Block::names))
            .collect()
    }
}

fn header<'s>(x: &'s Family<'s>) -> Result<Header<'s>, Error> {
    let family = x.upper();
    let place = || format!("the family `{}`", x.spec().name);

    let head = Block::Defines(vec![
        Define {
            name: Name {
                place: place(),
                c: format!("{family}_FAMILY_NAME"),
            },
            value: quoted(|| "the spec".to_owned(), &x.spec().name)?,
        },
        Define {
            name: Name {
                place: place(),
                c: format!("{family}_FAMILY_VERSION"),
            },
            value: "1".to_owned(),
        },
    ]);

    let definitions = x
        .spec()
        .definitions
        .iter()
        .flatten()
        .map(|d| definition(x, d))
        .collect::<Result<Vec<_>, Error>>()?;

    let enums = sets(x).chain([commands(x)?]).map(Block::Enum);

    let header = Header {
        guard: Name {
            place: format!("the include guard of `{}`", x.header),
            c: format!("_UAPI_{}", guard(&x.header)),
        },
        blocks: [head].into_iter().chain(definitions).chain(enums).collect(),
    };

    unique(header.names())?;

    unique(header.blocks.iter().filter_map(Block::tag))?;

    Ok(header)
}

pub(crate) fn names(x: &Family<'_>) -> Result<Vec<Name>, Error> {
    header(x).map(|x| x.names())
}

pub(crate) fn render(x: &Family<'_>, kernel_doc: bool) -> Result<String, Error> {
    let header = header(x)?;
    let guard = &header.guard.c;

    let mut out = x.preamble();

    out.extend([
        String::new(),
        format!("#ifndef {guard}"),
        format!("#define {guard}"),
    ]);

    for block in &header.blocks {
        out.push(String::new());
        out.extend(block.render(kernel_doc));
    }

    out.extend([String::new(), format!("#endif /* {guard} */")]);

    Ok(text(out))
}
