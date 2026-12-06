use crate::{
    Error,
    family::{Family, byte, lower, unsupported},
    policy::{Policy, policies},
    text::{Ident, Include, Macro, unique},
    uapi,
};
use netlinker_build::spec::{DontValidate, OpFlag, Operation, Strict};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) validate_guard: Option<String>,
    pub(crate) resv_start_op_guard: Option<String>,
    pub(crate) parallel_ops: bool,
    pub(crate) netnsok: bool,
}

impl Settings {
    pub(crate) const fn new() -> Self {
        Self {
            validate_guard: None,
            resv_start_op_guard: None,
            parallel_ops: false,
            netnsok: false,
        }
    }
}

enum Value {
    Name(Ident),
    Fixed(&'static str),
    Joined(Vec<&'static str>),
    Size(Ident),
}

impl Value {
    fn text(&self) -> String {
        match self {
            Self::Name(x) => x.to_string(),
            Self::Fixed(x) => (*x).to_owned(),
            Self::Joined(xs) => xs.join(" | "),
            Self::Size(x) => format!("ARRAY_SIZE({x})"),
        }
    }
}

struct Field {
    name: &'static str,
    value: Value,
    guard: Option<Macro>,
}

impl Field {
    const fn plain(name: &'static str, value: Value) -> Self {
        Self {
            name,
            value,
            guard: None,
        }
    }

    fn render(&self, indent: &str) -> Vec<String> {
        let line = format!("{indent}.{} = {},", self.name, self.value.text());

        match &self.guard {
            Some(guard) => vec![format!("#ifdef {guard}"), line, "#endif".to_owned()],
            None => vec![line],
        }
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Do,
    Dump,
}

impl Mode {
    const fn key(self) -> &'static str {
        match self {
            Self::Do => "do",
            Self::Dump => "dump",
        }
    }

    const fn handler(self) -> &'static str {
        match self {
            Self::Do => "doit",
            Self::Dump => "dumpit",
        }
    }

    const fn parameters(self) -> &'static str {
        match self {
            Self::Do => "struct sk_buff *skb, struct genl_info *info",
            Self::Dump => "struct sk_buff *skb, struct netlink_callback *cb",
        }
    }
}

struct Handler {
    mode: Mode,
    name: Ident,
}

impl Handler {
    fn new(x: &Family<'_>, op: &Operation<Strict>, mode: Mode) -> Result<Self, Error> {
        Ok(Self {
            mode,
            name: Ident::new(
                format!("the `{}` handler of operation `{}`", mode.key(), op.name),
                format!(
                    "{}_nl_{}_{}",
                    lower(&x.spec().name),
                    lower(&op.name),
                    mode.handler()
                ),
            )?,
        })
    }

    fn prototype(&self) -> String {
        format!("static int {}({});", self.name, self.mode.parameters())
    }

    fn field(&self) -> Field {
        Field::plain(self.mode.handler(), Value::Name(self.name.clone()))
    }
}

struct Entry {
    handlers: Vec<Handler>,
    hooks: Vec<Ident>,
    fields: Vec<Field>,
}

fn refuse(place: impl Fn() -> String, constructs: &[(&'static str, bool)]) -> Result<(), Error> {
    match constructs.iter().find(|(_, present)| *present) {
        Some((construct, _)) => Err(unsupported(place(), construct)),
        None => Ok(()),
    }
}

const fn flag(x: OpFlag) -> &'static str {
    match x {
        OpFlag::AdminPerm => "GENL_ADMIN_PERM",
        OpFlag::UnsAdminPerm => "GENL_UNS_ADMIN_PERM",
    }
}

const fn validation(x: DontValidate) -> &'static str {
    match x {
        DontValidate::Strict => "GENL_DONT_VALIDATE_STRICT",
        DontValidate::Dump => "GENL_DONT_VALIDATE_DUMP",
        DontValidate::DumpStrict => "GENL_DONT_VALIDATE_DUMP_STRICT",
    }
}

fn joined<T: Copy>(xs: Option<&Vec<T>>, name: fn(T) -> &'static str) -> Option<Value> {
    let xs: Vec<_> = xs.into_iter().flatten().map(|x| name(*x)).collect();

    (!xs.is_empty()).then_some(Value::Joined(xs))
}

fn hook(op: &Operation<Strict>, key: &str, x: Option<&String>) -> Result<Option<Ident>, Error> {
    x.map(|c| {
        Ident::new(
            format!("the `dump.{key}` of operation `{}`", op.name),
            c.clone(),
        )
    })
    .transpose()
}

fn checked(op: &Operation<Strict>) -> Result<(), Error> {
    let place = || format!("operation `{}`", op.name);

    let hooked = op
        .r#do
        .as_ref()
        .is_some_and(|x| x.pre.is_some() || x.post.is_some());

    refuse(
        place,
        &[
            ("`pre` or `post` on a `do` in the family header", hooked),
            (
                "`config-cond` in the family header",
                op.config_cond.is_some(),
            ),
            (
                "a notification in the family header",
                op.notify.is_some() || op.event.is_some(),
            ),
            ("`mcgrp` in the family header", op.mcgrp.is_some()),
        ],
    )?;

    let requested = op
        .dump
        .as_ref()
        .and_then(|x| x.request.as_ref())
        .and_then(|x| x.attributes.as_ref())
        .is_some_and(|x| !x.is_empty());

    let skipped = op
        .dont_validate
        .iter()
        .flatten()
        .any(|x| *x == DontValidate::Dump);

    match requested && !skipped {
        true => Err(Error::Unvalidated { place: place() }),
        false => Ok(()),
    }
}

struct Guards {
    validate: Option<Macro>,
    resv_start_op: Option<Macro>,
}

fn guard(place: &str, x: Option<&String>) -> Result<Option<Macro>, Error> {
    x.map(|x| Macro::new(place, x)).transpose()
}

fn guards(settings: &Settings) -> Result<Guards, Error> {
    Ok(Guards {
        validate: guard("the validate guard", settings.validate_guard.as_ref())?,
        resv_start_op: guard(
            "the resv_start_op guard",
            settings.resv_start_op_guard.as_ref(),
        )?,
    })
}

fn entry(x: &Family<'_>, guards: &Guards, op: &Operation<Strict>) -> Result<Option<Entry>, Error> {
    checked(op)?;

    let dump = op.dump.as_ref();
    let start = hook(op, "pre", dump.and_then(|x| x.pre.as_ref()))?;
    let done = hook(op, "post", dump.and_then(|x| x.post.as_ref()))?;

    let doit = op
        .r#do
        .as_ref()
        .map(|_| Handler::new(x, op, Mode::Do))
        .transpose()?;

    let dumpit = dump.map(|_| Handler::new(x, op, Mode::Dump)).transpose()?;

    let validate = joined(op.dont_validate.as_ref(), validation).map(|value| Field {
        name: "validate",
        value,
        guard: guards.validate.clone(),
    });

    let command = x
        .commands()
        .name(format!("operation `{}`", op.name), &op.name)?;

    let fields = [
        Some(Field::plain("cmd", Value::Name(command))),
        joined(op.flags.as_ref(), flag).map(|x| Field::plain("flags", x)),
        validate,
        doit.as_ref().map(Handler::field),
        start.clone().map(|x| Field::plain("start", Value::Name(x))),
        dumpit.as_ref().map(Handler::field),
        done.clone().map(|x| Field::plain("done", Value::Name(x))),
    ]
    .into_iter()
    .flatten()
    .collect();

    let handlers: Vec<_> = doit.into_iter().chain(dumpit).collect();

    Ok((!handlers.is_empty()).then_some(Entry {
        handlers,
        hooks: start.into_iter().chain(done).collect(),
        fields,
    }))
}

fn headers(x: &Family<'_>) -> Result<Vec<Include>, Error> {
    x.spec()
        .kernel_family
        .iter()
        .flat_map(|k| k.headers.iter().flatten())
        .map(|h| Include::new("kernel-family.headers", h.clone()))
        .collect()
}

fn braced(open: String, body: impl IntoIterator<Item = String>, close: &str) -> Vec<String> {
    [open]
        .into_iter()
        .chain(body)
        .chain([close.to_owned()])
        .collect()
}

fn table(name: &Ident, entries: &[Entry]) -> Vec<String> {
    let entries = entries.iter().flat_map(|e| {
        braced(
            "\t{".to_owned(),
            e.fields.iter().flat_map(|f| f.render("\t\t")),
            "\t},",
        )
    });

    braced(
        format!("static const struct genl_ops {name}[] = {{"),
        entries,
        "};",
    )
}

fn macros(x: &Family<'_>) -> Result<[Ident; 2], Error> {
    let family = x.upper();
    let place = || format!("the family `{}`", x.spec().name);

    Ok([
        Ident::new(place(), format!("{family}_FAMILY_NAME"))?,
        Ident::new(place(), format!("{family}_FAMILY_VERSION"))?,
    ])
}

fn record(
    x: &Family<'_>,
    guards: Guards,
    settings: &Settings,
    [family_name, version]: [Ident; 2],
    name: &Ident,
    table: &Ident,
) -> Result<Vec<String>, Error> {
    let count = "the count of the operations";

    byte(
        count.to_owned(),
        "`.resv_start_op`",
        x.resolved
            .operations()
            .filter_map(|op| op.request)
            .max()
            .map_or(0, |n| i64::from(n) + 1),
    )?;

    let fields = [
        Some(Field::plain("name", Value::Name(family_name))),
        Some(Field::plain("version", Value::Name(version))),
        Some(Field::plain("module", Value::Fixed("THIS_MODULE"))),
        settings
            .netnsok
            .then(|| Field::plain("netnsok", Value::Fixed("true"))),
        settings
            .parallel_ops
            .then(|| Field::plain("parallel_ops", Value::Fixed("true"))),
        Some(Field::plain("ops", Value::Name(table.clone()))),
        Some(Field::plain("n_ops", Value::Size(table.clone()))),
        Some(Field {
            name: "resv_start_op",
            value: Value::Name(x.commands().count(count.to_owned())?),
            guard: guards.resv_start_op,
        }),
    ];

    Ok(braced(
        format!("static struct genl_family {name} = {{"),
        fields.iter().flatten().flat_map(|f| f.render("\t")),
        "};",
    ))
}

fn entries(x: &Family<'_>, guards: &Guards) -> Result<Vec<Entry>, Error> {
    let entries = x
        .spec()
        .operations
        .list
        .iter()
        .filter_map(|op| entry(x, guards, op).transpose())
        .collect::<Result<Vec<_>, Error>>()?;

    match entries.is_empty() {
        true => Err(unsupported(
            "operations".to_owned(),
            "a family header with no `do` or `dump`",
        )),
        false => Ok(entries),
    }
}

pub(crate) fn render(x: &Family<'_>, settings: &Settings) -> Result<String, Error> {
    let guards = guards(settings)?;

    let spec = x.spec();

    refuse(
        || "the spec".to_owned(),
        &[
            (
                "`mcast-groups` in the family header",
                spec.mcast_groups.is_some(),
            ),
            (
                "`kernel-family.sock-priv` in the family header",
                spec.kernel_family
                    .as_ref()
                    .is_some_and(|k| k.sock_priv.is_some()),
            ),
        ],
    )?;

    let headers = headers(x)?;
    let entries = entries(x, &guards)?;
    let policies = policies(x)?;
    let family = lower(&spec.name);

    let place = "the include guard of the family header";

    let guard = Ident::new(place.to_owned(), format!("{}_NL_FAMILY_H", x.upper()))?
        .behind(place.to_owned(), "_");

    let record_name = Ident::new(
        "the family record".to_owned(),
        format!("{family}_nl_family"),
    )?;

    let table_name = Ident::new("the operation table".to_owned(), format!("{family}_nl_ops"))?;

    let handlers = entries.iter().flat_map(|e| &e.handlers);

    let macros = macros(x)?;

    let uapi = uapi::names(x).into_iter().flatten().chain(uapi::enums(x)?);

    let mut hooks = BTreeSet::new();

    unique(
        macros
            .iter()
            .cloned()
            .chain(uapi)
            .chain([guard.clone()])
            .chain(policies.iter().map(|p| p.name.clone()))
            .chain([record_name.clone(), table_name.clone()])
            .chain(handlers.clone().map(|h| h.name.clone()))
            .chain(
                entries
                    .iter()
                    .flat_map(|e| &e.hooks)
                    .filter(|x| hooks.insert(x.to_string()))
                    .cloned(),
            ),
    )?;

    let includes = [
        vec![
            "#include <net/genetlink.h>".to_owned(),
            "#include <net/netlink.h>".to_owned(),
        ],
        vec![format!("#include <{}>", x.header)],
    ];

    let record = record(x, guards, settings, macros, &record_name, &table_name)?;

    let headers: Vec<String> = headers.iter().map(|h| format!("#include <{h}>")).collect();

    let blocks = includes
        .into_iter()
        .chain((!headers.is_empty()).then_some(headers))
        .chain(policies.iter().map(Policy::render))
        .chain([
            vec![format!("static struct genl_family {record_name};")],
            handlers.map(Handler::prototype).collect(),
            table(&table_name, &entries),
            record,
        ]);

    Ok(x.file(&guard, blocks))
}
