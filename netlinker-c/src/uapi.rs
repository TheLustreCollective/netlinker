use crate::{
    Error,
    family::{Family, Prefix, guard, lower, text, upper},
};
use netlinker_build::spec::{Definition, DefinitionType, Literal, Scope};

struct Member<'s> {
    name: String,
    value: i64,
    doc: Option<&'s str>,
}

struct Enum<'s> {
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

    for word in doc.split_whitespace().map(|x| x.replace("*/", "* /")) {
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

impl Enum<'_> {
    fn kernel_doc(&self, name: &str) -> Vec<String> {
        let head = match self.doc {
            Some(doc) => wrap(format!("enum {name} -"), doc),
            None => vec![format!(" * enum {name}")],
        };

        let members = self
            .members
            .iter()
            .filter_map(|x| x.doc.map(|doc| wrap(format!("@{}:", x.name), doc)))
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

fn unsupported(place: String, construct: &'static str) -> Error {
    Error::Unsupported { place, construct }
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

const LARGEST_FLAG_BIT: i64 = 30;

fn quoted(x: &str) -> String {
    let body: String = x
        .chars()
        .flat_map(|c| match c {
            '"' | '\\' => vec!['\\', c],
            _ => vec![c],
        })
        .collect();

    format!("\"{body}\"")
}

fn definition<'s>(
    x: &Family<'s>,
    d: &'s Definition,
    kernel_doc: bool,
) -> Result<Vec<String>, Error> {
    let place = || format!("definition `{}`", d.name);

    if d.header.is_some() {
        return Err(unsupported(place(), "a definition with a `header`"));
    }

    if matches!(d.scope, Some(Scope::Kernel | Scope::User)) {
        return Err(unsupported(place(), "a definition out of the uAPI scope"));
    }

    let name = format!("{}_{}", x.upper(), upper(&d.name));

    let values = || {
        d.values()
            .ok_or_else(|| unsupported(place(), "a named `value-start`"))
    };

    let render_max = d.render_max == Some(true);

    let (members, explicit, max) = match d.r#type {
        DefinitionType::Const => {
            return match &d.value {
                Some(Literal::Int(v)) => Ok(vec![format!("#define {name}\t{v}")]),
                Some(Literal::Name(v)) => Ok(vec![format!("#define {name}\t{}", quoted(v))]),
                None => Err(unsupported(place(), "a `const` with no `value`")),
            };
        }
        DefinitionType::Flags if render_max => {
            return Err(unsupported(place(), "`render-max` on flags"));
        }
        DefinitionType::Enum => (
            values()?
                .map(|v| {
                    let (entry, value) = v?;

                    Ok((entry, int(place, "an entry value", value)?))
                })
                .collect::<Result<Vec<_>, Error>>()?,
            false,
            render_max.then(|| Prefix::new(format!("{name}_"))),
        ),
        DefinitionType::Flags => (
            values()?
                .map(|v| {
                    let (entry, bit) = v?;

                    match bit {
                        0..=LARGEST_FLAG_BIT => Ok((entry, 1 << bit)),
                        _ => Err(Error::Range {
                            place: place(),
                            what: "a flag bit",
                            value: bit,
                            min: 0,
                            max: LARGEST_FLAG_BIT,
                        }),
                    }
                })
                .collect::<Result<Vec<_>, Error>>()?,
            true,
            None,
        ),
        DefinitionType::Struct => return Err(unsupported(place(), "a `struct`")),
    };

    if members.is_empty() && max.is_none() {
        return Err(unsupported(place(), "an enum with no entries"));
    }

    Ok(Enum {
        name: Some(lower(&format!("{}-{}", x.spec().name, d.name))),
        doc: d.doc.as_deref(),
        members: members
            .into_iter()
            .map(|(entry, value)| Member {
                name: format!("{name}_{}", upper(&entry.name)),
                value,
                doc: entry.doc.as_deref(),
            })
            .collect(),
        explicit,
        max,
    }
    .render(kernel_doc))
}

fn sets<'s>(x: &'s Family<'s>) -> impl Iterator<Item = Enum<'s>> {
    x.resolved
        .sets()
        .filter(|set| set.spec.subset_of.is_none())
        .map(|set| {
            let prefix = x.prefix(set.spec);

            Enum {
                name: set.spec.enum_name.clone().flatten().map(|x| lower(&x)),
                doc: set.spec.doc.as_deref(),
                members: set
                    .attributes()
                    .map(|a| Member {
                        name: prefix.name(&a.spec.name),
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
                    name: prefix.name(&op.spec.name),
                    value: i64::from(value),
                    doc: Some(&op.spec.doc),
                })
            })
            .collect::<Result<_, Error>>()?,
        explicit: false,
        max: Some(prefix),
    })
}

pub(crate) fn render(x: &Family<'_>, kernel_doc: bool) -> Result<String, Error> {
    let family = x.upper();
    let guard = format!("_UAPI_{}", guard(&x.uapi_header()));

    let mut out = x.preamble();

    out.extend([
        String::new(),
        format!("#ifndef {guard}"),
        format!("#define {guard}"),
        String::new(),
        format!("#define {family}_FAMILY_NAME\t{}", quoted(&x.spec().name)),
        format!("#define {family}_FAMILY_VERSION\t1"),
    ]);

    for d in x.spec().definitions.iter().flatten() {
        out.push(String::new());
        out.extend(definition(x, d, kernel_doc)?);
    }

    let enums = sets(x).chain([commands(x)?]);

    for e in enums {
        out.push(String::new());
        out.extend(e.render(kernel_doc));
    }

    out.extend([String::new(), format!("#endif /* {guard} */")]);

    Ok(text(out))
}
