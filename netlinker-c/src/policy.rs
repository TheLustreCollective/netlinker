use crate::{
    Error,
    family::{Family, flags, lower, text, unsupported, upper},
};
use netlinker_build::{
    resolve::{Attr, Set},
    spec::{AttrType, ByteOrder, Checks, DefinitionType, Literal, Strict, SubOperation},
};
use ordermap::OrderSet;

struct Policy {
    name: String,
    comment: Option<String>,
    max: String,
    entries: Vec<String>,
}

impl Policy {
    fn render(&self) -> Vec<String> {
        self.comment
            .iter()
            .cloned()
            .chain([format!(
                "static const struct nla_policy {}[{} + 1] = {{",
                self.name, self.max
            )])
            .chain(self.entries.iter().cloned())
            .chain(["};".to_owned()])
            .collect()
    }
}

struct Bounds {
    min: i64,
    max: i64,
}

const UNSIGNED: Bounds = Bounds {
    min: 0,
    max: i16::MAX as i64,
};

const SIGNED: Bounds = Bounds {
    min: i16::MIN as i64,
    max: i16::MAX as i64,
};

struct Check<'a> {
    family: &'a Family<'a>,
    place: String,
}

impl Check<'_> {
    fn misplaced(&self, check: &'static str) -> Error {
        Error::Check {
            place: self.place.clone(),
            check,
        }
    }

    fn forbid(&self, checks: &[(&'static str, bool)]) -> Result<(), Error> {
        match checks.iter().find(|(_, present)| *present) {
            Some((check, _)) => Err(self.misplaced(check)),
            None => Ok(()),
        }
    }

    fn literal(&self, what: &'static str, x: &Literal, bounds: &Bounds) -> Result<String, Error> {
        let (value, text) = match x {
            Literal::Int(v) => (*v, v.to_string()),
            Literal::Name(name) => (
                self.constant(name)?,
                format!("{}_{}", self.family.upper(), upper(name)),
            ),
        };

        match (bounds.min..=bounds.max).contains(&value) {
            true => Ok(text),
            false => Err(Error::Range {
                place: self.place.clone(),
                what,
                value,
                min: bounds.min,
                max: bounds.max,
            }),
        }
    }

    fn constant(&self, name: &str) -> Result<i64, Error> {
        match self.family.resolved.definition(name) {
            Some(d) if d.r#type == DefinitionType::Const => match d.value {
                Some(Literal::Int(v)) => Some(v),
                _ => None,
            },
            _ => None,
        }
        .ok_or_else(|| Error::Reference {
            place: self.place.clone(),
            kind: "integer constant",
            name: name.to_owned(),
        })
    }

    fn mask(&self, name: &str) -> Result<i64, Error> {
        match self.family.resolved.definition(name) {
            Some(d) if d.r#type == DefinitionType::Flags => {
                Ok(flags(d)?.iter().fold(0, |mask, (_, bit)| mask | bit))
            }
            _ => Err(Error::Reference {
                place: self.place.clone(),
                kind: "flags definition",
                name: name.to_owned(),
            }),
        }
    }

    fn integer(&self, nla: &str, signed: bool, checks: &Checks) -> Result<String, Error> {
        self.forbid(&[
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
            ("flags-mask", signed && checks.flags_mask.is_some()),
        ])?;

        let bounds = match signed {
            true => &SIGNED,
            false => &UNSIGNED,
        };

        let min = checks
            .min
            .as_ref()
            .map(|x| self.literal("min", x, bounds))
            .transpose()?;

        let max = checks
            .max
            .as_ref()
            .map(|x| self.literal("max", x, bounds))
            .transpose()?;

        match (&checks.flags_mask, min, max) {
            (Some(name), None, None) => {
                Ok(format!("NLA_POLICY_MASK({nla}, {:#x})", self.mask(name)?))
            }
            (Some(_), _, _) => Err(unsupported(
                self.place.clone(),
                "`flags-mask` with `min` or `max`",
            )),
            (None, None, None) => Ok(format!("{{ .type = {nla}, }}")),
            (None, Some(min), None) => Ok(format!("NLA_POLICY_MIN({nla}, {min})")),
            (None, None, Some(max)) => Ok(format!("NLA_POLICY_MAX({nla}, {max})")),
            (None, Some(min), Some(max)) => Ok(format!("NLA_POLICY_RANGE({nla}, {min}, {max})")),
        }
    }

    fn length(&self, what: &'static str, x: Option<&Literal>) -> Result<Option<String>, Error> {
        x.map(|x| self.literal(what, x, &UNSIGNED)).transpose()
    }

    fn string(&self, checks: &Checks) -> Result<String, Error> {
        self.forbid(&[
            ("min", checks.min.is_some()),
            ("max", checks.max.is_some()),
            ("flags-mask", checks.flags_mask.is_some()),
            ("min-len", checks.min_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
        ])?;

        Ok(match self.length("max-len", checks.max_len.as_ref())? {
            Some(len) => format!("{{ .type = NLA_NUL_STRING, .len = {len}, }}"),
            None => "{ .type = NLA_NUL_STRING, }".to_owned(),
        })
    }

    fn binary(&self, checks: &Checks) -> Result<String, Error> {
        self.forbid(&[
            ("min", checks.min.is_some()),
            ("max", checks.max.is_some()),
            ("flags-mask", checks.flags_mask.is_some()),
        ])?;

        let exact = self.length("exact-len", checks.exact_len.as_ref())?;
        let min = self.length("min-len", checks.min_len.as_ref())?;
        let max = self.length("max-len", checks.max_len.as_ref())?;

        match (exact, min, max) {
            (Some(len), None, None) => Ok(format!("NLA_POLICY_EXACT_LEN({len})")),
            (Some(_), _, _) => Err(unsupported(
                self.place.clone(),
                "`exact-len` with `min-len` or `max-len`",
            )),
            (None, None, None) => Ok("{ .type = NLA_BINARY, }".to_owned()),
            (None, None, Some(max)) => Ok(format!("{{ .type = NLA_BINARY, .len = {max}, }}")),
            (None, Some(min), None) => Ok(format!("NLA_POLICY_MIN_LEN({min})")),
            (None, Some(min), Some(max)) => {
                Ok(format!("NLA_POLICY_RANGE(NLA_BINARY, {min}, {max})"))
            }
        }
    }

    fn any(&self, checks: &Checks) -> Result<(), Error> {
        self.forbid(&[
            ("min", checks.min.is_some()),
            ("max", checks.max.is_some()),
            ("flags-mask", checks.flags_mask.is_some()),
            ("min-len", checks.min_len.is_some()),
            ("max-len", checks.max_len.is_some()),
            ("exact-len", checks.exact_len.is_some()),
        ])
    }
}

const NO_CHECKS: Checks = Checks {
    flags_mask: None,
    min: None,
    max: None,
    min_len: None,
    max_len: None,
    exact_len: None,
    unterminated_ok: None,
};

const fn scalar(x: AttrType, order: Option<ByteOrder>) -> Option<(&'static str, bool)> {
    match (x, order) {
        (AttrType::U16, Some(ByteOrder::BigEndian)) => Some(("NLA_BE16", false)),
        (AttrType::U32, Some(ByteOrder::BigEndian)) => Some(("NLA_BE32", false)),
        (_, Some(_)) => None,
        (AttrType::U8, None) => Some(("NLA_U8", false)),
        (AttrType::U16, None) => Some(("NLA_U16", false)),
        (AttrType::U32, None) => Some(("NLA_U32", false)),
        (AttrType::U64, None) => Some(("NLA_U64", false)),
        (AttrType::Uint, None) => Some(("NLA_UINT", false)),
        (AttrType::S8, None) => Some(("NLA_S8", true)),
        (AttrType::S16, None) => Some(("NLA_S16", true)),
        (AttrType::S32, None) => Some(("NLA_S32", true)),
        (AttrType::S64, None) => Some(("NLA_S64", true)),
        (AttrType::Sint, None) => Some(("NLA_SINT", true)),
        (_, None) => None,
    }
}

fn nested_name(x: &Family<'_>, set: &str) -> String {
    format!("{}_{}_nl_policy", lower(&x.spec().name), lower(set))
}

fn entry(x: &Family<'_>, set: &str, a: &Attr<'_, Strict>) -> Result<Option<String>, Error> {
    let check = Check {
        family: x,
        place: format!("attribute `{set}.{}`", a.spec.name),
    };

    let ty = *a
        .property(|x| x.r#type.as_ref())
        .ok_or_else(|| Error::NoType {
            place: check.place.clone(),
        })?;

    let checks = a.property(|x| x.checks.as_ref()).unwrap_or(&NO_CHECKS);
    let order = a.property(|x| x.byte_order.as_ref()).copied();

    let policy = match ty {
        AttrType::Unused | AttrType::Pad => return Ok(None),
        AttrType::Flag => {
            check.any(checks)?;

            "{ .type = NLA_FLAG, }".to_owned()
        }
        AttrType::String => check.string(checks)?,
        AttrType::Binary => check.binary(checks)?,
        AttrType::Nest => {
            check.any(checks)?;

            match a.property(|x| x.nested_attributes.as_ref()) {
                Some(nested) => format!("NLA_POLICY_NESTED({})", nested_name(x, nested)),
                None => "{ .type = NLA_NESTED, }".to_owned(),
            }
        }
        AttrType::IndexedArray | AttrType::NestTypeValue | AttrType::Bitfield32 => {
            return Err(unsupported(check.place, "this attribute type in a policy"));
        }
        _ => {
            let (nla, signed) = scalar(ty, order)
                .ok_or_else(|| unsupported(check.place.clone(), "this `byte-order`"))?;

            check.integer(nla, signed, checks)?
        }
    };

    Ok(Some(policy))
}

fn policy<'s>(
    x: &Family<'s>,
    set: &Set<'s, Strict>,
    name: String,
    comment: Option<String>,
    attributes: Vec<&Attr<'s, Strict>>,
) -> Result<Policy, Error> {
    let prefix = x.prefix(set.spec);

    let mut attributes = attributes;

    attributes.sort_by_key(|a| a.value);

    let entries = attributes
        .into_iter()
        .filter_map(|a| {
            entry(x, &set.spec.name, a)
                .map(|e| e.map(|e| format!("\t[{}] = {e},", prefix.name(&a.spec.name))))
                .transpose()
        })
        .collect::<Result<_, Error>>()?;

    Ok(Policy {
        name,
        comment,
        max: prefix.max(),
        entries,
    })
}

struct Request<'s> {
    set: &'s Set<'s, Strict>,
    name: String,
    comment: String,
    attributes: Vec<&'s Attr<'s, Strict>>,
}

fn requests<'s>(x: &'s Family<'s>) -> Result<Vec<Request<'s>>, Error> {
    let family = lower(&x.spec().name);
    let commands = x.commands();

    let mut out = vec![];

    for op in x.resolved.operations() {
        let modes: Vec<(&str, &Vec<String>)> = [("do", &op.spec.r#do), ("dump", &op.spec.dump)]
            .into_iter()
            .filter_map(|(mode, x): (_, &Option<SubOperation>)| {
                let names = x.as_ref()?.request.as_ref()?.attributes.as_ref()?;

                (!names.is_empty()).then_some((mode, names))
            })
            .collect();

        let place = || format!("operation `{}`", op.spec.name);

        for (mode, names) in &modes {
            let set_name = op
                .spec
                .attribute_set
                .as_ref()
                .ok_or_else(|| unsupported(place(), "a request with no `attribute-set`"))?;

            let set = x.resolved.set(set_name).ok_or_else(|| Error::Reference {
                place: place(),
                kind: "attribute set",
                name: set_name.clone(),
            })?;

            let attributes = names
                .iter()
                .map(|name| {
                    set.attribute(name).ok_or_else(|| Error::Reference {
                        place: place(),
                        kind: "attribute",
                        name: name.clone(),
                    })
                })
                .collect::<Result<_, Error>>()?;

            let op_name = lower(&op.spec.name);

            out.push(Request {
                set,
                name: match modes.len() {
                    1 => format!("{family}_{op_name}_nl_policy"),
                    _ => format!("{family}_{op_name}_{mode}_nl_policy"),
                },
                comment: format!("/* {} - {mode} */", commands.name(&op.spec.name)),
                attributes,
            });
        }
    }

    Ok(out)
}

fn nests<'s>(set: &'s Set<'s, Strict>) -> impl Iterator<Item = &'s String> {
    set.attributes()
        .filter_map(|a| match a.property(|x| x.r#type.as_ref()) {
            Some(AttrType::Nest) => a.property(|x| x.nested_attributes.as_ref()),
            _ => None,
        })
}

struct Walk<'s> {
    family: &'s Family<'s>,
    done: OrderSet<&'s str>,
    path: Vec<&'s str>,
}

impl<'s> Walk<'s> {
    fn visit(&mut self, name: &'s str) -> Result<(), Error> {
        if self.done.contains(name) {
            return Ok(());
        }

        if self.path.contains(&name) {
            return Err(Error::Cycle {
                set: name.to_owned(),
            });
        }

        let set = self
            .family
            .resolved
            .set(name)
            .ok_or_else(|| Error::Reference {
                place: format!("attribute set `{name}`"),
                kind: "attribute set",
                name: name.to_owned(),
            })?;

        self.path.push(name);

        for nested in nests(set) {
            self.visit(nested)?;
        }

        self.path.pop();
        self.done.insert(name);

        Ok(())
    }
}

pub(crate) fn render(x: &Family<'_>) -> Result<String, Error> {
    let guard = format!("_{}_NL_POLICY_H", x.upper());
    let requests = requests(x)?;

    let mut walk = Walk {
        family: x,
        done: OrderSet::new(),
        path: vec![],
    };

    for request in &requests {
        for a in &request.attributes {
            if a.property(|x| x.r#type.as_ref()) == Some(&AttrType::Nest)
                && let Some(nested) = a.property(|x| x.nested_attributes.as_ref())
            {
                walk.visit(nested)?;
            }
        }
    }

    let nested = walk.done.iter().map(|name| {
        let set = x.resolved.set(name).ok_or_else(|| Error::Reference {
            place: format!("attribute set `{name}`"),
            kind: "attribute set",
            name: (*name).to_owned(),
        })?;

        policy(
            x,
            set,
            nested_name(x, name),
            None,
            set.attributes().collect(),
        )
    });

    let ops = requests.iter().map(|r| {
        policy(
            x,
            r.set,
            r.name.clone(),
            Some(r.comment.clone()),
            r.attributes.clone(),
        )
    });

    let policies = nested.chain(ops).collect::<Result<Vec<_>, Error>>()?;

    let mut names = OrderSet::new();

    if let Some(p) = policies.iter().find(|p| !names.insert(p.name.as_str())) {
        return Err(Error::Collision {
            name: p.name.clone(),
        });
    }

    let mut out = x.preamble();

    out.extend([
        String::new(),
        format!("#ifndef {guard}"),
        format!("#define {guard}"),
        String::new(),
        "#include <net/netlink.h>".to_owned(),
        String::new(),
        format!("#include <{}>", x.uapi_header()),
    ]);

    for p in &policies {
        out.push(String::new());
        out.extend(p.render());
    }

    out.extend([String::new(), format!("#endif /* {guard} */")]);

    Ok(text(out))
}
