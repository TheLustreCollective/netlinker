use crate::{
    Error,
    family::{Family, byte, lower, unsupported},
    policy::{Policy, policies},
    text::{Ident, Include, Macro, unique},
    uapi,
};
use genco::{lang::c, prelude::*};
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

impl FormatInto<C> for &Value {
    fn format_into(self, tokens: &mut c::Tokens) {
        quote_in! { *tokens =>
            $(match self {
                Value::Name(x) => $x,
                Value::Fixed(x) => $(*x),
                Value::Joined(xs) => $(for x in xs join ( | ) => $(*x)),
                Value::Size(x) => ARRAY_SIZE($x),
            })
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
}

impl FormatInto<C> for &Field {
    fn format_into(self, tokens: &mut c::Tokens) {
        quote_in! { *tokens =>
            $(if let Some(guard) = &self.guard => #ifdef $guard)
            .$(self.name) = $(&self.value),
            $(if self.guard.is_some() => #endif)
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

    fn prototype(&self) -> c::Tokens {
        quote! {
            static int $(&self.name)($(match self.mode {
                Mode::Do => { struct sk_buff *skb, struct genl_info *info }
                Mode::Dump => { struct sk_buff *skb, struct netlink_callback *cb }
            }));
        }
    }

    fn field(&self) -> Field {
        Field::plain(self.mode.handler(), Value::Name(self.name.clone()))
    }
}

struct Dump {
    handler: Handler,
    start: Option<Ident>,
    done: Option<Ident>,
}

impl Dump {
    fn hooks(&self) -> impl Iterator<Item = &Ident> {
        self.start.iter().chain(&self.done)
    }
}

enum Handlers {
    Do(Handler),
    Dump(Dump),
    Both(Handler, Dump),
}

impl Handlers {
    fn new(doit: Option<Handler>, dump: Option<Dump>) -> Option<Self> {
        match (doit, dump) {
            (Some(doit), Some(dump)) => Some(Self::Both(doit, dump)),
            (Some(doit), None) => Some(Self::Do(doit)),
            (None, Some(dump)) => Some(Self::Dump(dump)),
            (None, None) => None,
        }
    }

    const fn doit(&self) -> Option<&Handler> {
        match self {
            Self::Do(x) | Self::Both(x, _) => Some(x),
            Self::Dump(_) => None,
        }
    }

    const fn dump(&self) -> Option<&Dump> {
        match self {
            Self::Dump(x) | Self::Both(_, x) => Some(x),
            Self::Do(_) => None,
        }
    }

    fn handlers(&self) -> impl Iterator<Item = &Handler> + Clone {
        self.doit()
            .into_iter()
            .chain(self.dump().map(|x| &x.handler))
    }
}

struct Entry {
    handlers: Handlers,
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

    let dump = dump
        .map(|_| {
            Ok::<_, Error>(Dump {
                handler: Handler::new(x, op, Mode::Dump)?,
                start,
                done,
            })
        })
        .transpose()?;

    let validate = joined(op.dont_validate.as_ref(), validation).map(|value| Field {
        name: "validate",
        value,
        guard: guards.validate.clone(),
    });

    let command = x
        .commands()
        .name(format!("operation `{}`", op.name), &op.name)?;

    let Some(handlers) = Handlers::new(doit, dump) else {
        return Ok(None);
    };

    let dump = handlers.dump();
    let named = |x: Option<&Ident>, name| x.map(|x| Field::plain(name, Value::Name(x.clone())));

    let fields = [
        Some(Field::plain("cmd", Value::Name(command))),
        joined(op.flags.as_ref(), flag).map(|x| Field::plain("flags", x)),
        validate,
        handlers.doit().map(Handler::field),
        named(dump.and_then(|x| x.start.as_ref()), "start"),
        dump.map(|x| x.handler.field()),
        named(dump.and_then(|x| x.done.as_ref()), "done"),
    ]
    .into_iter()
    .flatten()
    .collect();

    Ok(Some(Entry { handlers, fields }))
}

fn headers(x: &Family<'_>) -> Result<Vec<Include>, Error> {
    x.spec()
        .kernel_family
        .iter()
        .flat_map(|k| k.headers.iter().flatten())
        .map(|h| Include::new("kernel-family.headers", h.clone()))
        .collect()
}

fn table(name: &Ident, entries: &[Entry]) -> c::Tokens {
    quote! {
        static const struct genl_ops $name[] = {
            $(for entry in entries join ($['\r']) =>
            {
                $(for field in &entry.fields join ($['\r']) => $field)
            },
            )
        };
    }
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
) -> Result<c::Tokens, Error> {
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

    Ok(quote! {
        static struct genl_family $name = {
            $(for field in fields.iter().flatten() join ($['\r']) => $field)
        };
    })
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

    let handlers = entries.iter().flat_map(|e| e.handlers.handlers());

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
                    .filter_map(|e| e.handlers.dump())
                    .flat_map(Dump::hooks)
                    .filter(|x| hooks.insert(x.to_string()))
                    .cloned(),
            ),
    )?;

    let includes = quote! {
        #include <net/genetlink.h>
        #include <net/netlink.h>

        #include <$(&x.header)>
    };

    let headers = (!headers.is_empty()).then(|| {
        quote! {
            $(for header in &headers join ($['\r']) => #include <$header>)
        }
    });

    let record = record(x, guards, settings, macros, &record_name, &table_name)?;

    let blocks = [includes]
        .into_iter()
        .chain(headers)
        .chain(policies.iter().map(Policy::render))
        .chain([
            quote!(static struct genl_family $(&record_name);),
            quote!($(for handler in handlers join ($['\r']) => $(handler.prototype()))),
            table(&table_name, &entries),
            record,
        ]);

    x.file(&guard, blocks)
}
