mod handler;

use crate::{
    Error,
    family::{self, BYTE, Family, Mode, first_present, lower, unsupported},
    place::Place,
    policy::{Policies, policies},
    reply::{self, Message},
    text::{Ident, Include, Macro, Names},
    uapi,
};
use genco::{lang::c, prelude::*};
use handler::{Dump, Handler, Handlers};
use netlinker_build::{
    resolve::Kind,
    spec::{DontValidate, OpFlag, Operation, Strict},
};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) validate_guard: Option<String>,
    pub(crate) resv_start_op_guard: Option<String>,
    pub(crate) parallel_ops: bool,
    pub(crate) netnsok: bool,
    pub(crate) include_prefix: Option<String>,
    pub(crate) reply_header: Option<String>,
}

impl Settings {
    pub(crate) const fn new() -> Self {
        Self {
            validate_guard: None,
            resv_start_op_guard: None,
            parallel_ops: false,
            netnsok: false,
            include_prefix: None,
            reply_header: None,
        }
    }

    pub(crate) fn uapi(&self, x: &Family<'_>) -> Result<Include, Error> {
        match &self.include_prefix {
            Some(prefix) => x.header.prefixed("kernel_include_prefix", prefix),
            None => Ok(x.header.clone()),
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

struct Entry {
    handlers: Handlers,
    fields: Vec<Field>,
}

impl Names for Entry {
    fn names(&self) -> impl Iterator<Item = Ident> {
        self.handlers.handlers().flat_map(Names::names)
    }
}

fn refuse(place: impl Fn() -> Place, constructs: &[(&'static str, bool)]) -> Result<(), Error> {
    first_present(constructs, |construct| unsupported(place(), construct))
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

fn hook(
    op: &Operation<Strict>,
    key: &'static str,
    x: Option<&String>,
) -> Result<Option<Ident>, Error> {
    x.map(|c| Ident::new(Place::Hook(key, op.name.clone()), lower(c)))
        .transpose()
}

fn checked(op: &Operation<Strict>) -> Result<(), Error> {
    let place = || Place::Operation(op.name.clone());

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
        true => Err(Error::Unvalidated {
            place: place().to_string(),
        }),
        false => Ok(()),
    }
}

struct Guards {
    validate: Option<Macro>,
    resv_start_op: Option<Macro>,
}

fn guard(place: &Place, x: Option<&String>) -> Result<Option<Macro>, Error> {
    x.map(|x| Macro::new(place, x)).transpose()
}

fn guards(settings: &Settings) -> Result<Guards, Error> {
    Ok(Guards {
        validate: guard(
            &Place::Setting("validate"),
            settings.validate_guard.as_ref(),
        )?,
        resv_start_op: guard(
            &Place::Setting("resv_start_op"),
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
        .name(Place::Operation(op.name.clone()), &op.name)?;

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
    let place = || Place::Family(x.spec().name.clone());

    Ok([
        Ident::new(place(), format!("{family}_FAMILY_NAME"))?,
        Ident::new(place(), format!("{family}_FAMILY_VERSION"))?,
    ])
}

fn entries(x: &Family<'_>, guards: &Guards) -> Result<Vec<Entry>, Error> {
    let entries = x
        .resolved
        .operations()
        .filter(|op| op.kind() != Kind::Event)
        .filter_map(|op| entry(x, guards, op.spec).transpose())
        .collect::<Result<Vec<_>, Error>>()?;

    match entries.is_empty() {
        true => Err(unsupported(
            Place::Operations,
            "a family header with no `do` or `dump`",
        )),
        false => Ok(entries),
    }
}

struct Header<'x> {
    family: &'x Family<'x>,
    settings: &'x Settings,
    include: Include,
    guards: Guards,
    macros: [Ident; 2],
    uapi: Vec<Ident>,
    guard: Ident,
    headers: Vec<Include>,
    policies: Policies,
    record: Ident,
    table: Ident,
    entries: Vec<Entry>,
    reply: Option<(Include, Vec<Message>)>,
}

impl Names for Header<'_> {
    fn names(&self) -> impl Iterator<Item = Ident> {
        let mut hooks = BTreeSet::new();

        self.uapi
            .iter()
            .cloned()
            .chain([self.guard.clone()])
            .chain(self.policies.names())
            .chain([self.record.clone(), self.table.clone()])
            .chain(self.entries.iter().flat_map(Names::names))
            .chain(
                self.reply
                    .iter()
                    .flat_map(|(_, x)| x.iter().flat_map(Names::names)),
            )
            .chain(
                self.entries
                    .iter()
                    .filter_map(|e| e.handlers.dump())
                    .flat_map(Dump::hooks)
                    .filter(move |x| hooks.insert(x.to_string()))
                    .cloned(),
            )
    }
}

impl Header<'_> {
    fn record(&self) -> Result<c::Tokens, Error> {
        let x = self.family;
        let [family_name, version] = &self.macros;
        let count = Place::Count(Box::new(Place::Operations));

        BYTE.check(
            count.clone(),
            "`.resv_start_op`",
            x.resolved
                .operations()
                .filter_map(|op| op.request)
                .max()
                .map_or(0, |n| i64::from(n) + 1),
        )?;

        let fields = [
            Some(Field::plain("name", Value::Name(family_name.clone()))),
            Some(Field::plain("version", Value::Name(version.clone()))),
            Some(Field::plain("module", Value::Fixed("THIS_MODULE"))),
            self.settings
                .netnsok
                .then(|| Field::plain("netnsok", Value::Fixed("true"))),
            self.settings
                .parallel_ops
                .then(|| Field::plain("parallel_ops", Value::Fixed("true"))),
            Some(Field::plain("ops", Value::Name(self.table.clone()))),
            Some(Field::plain("n_ops", Value::Size(self.table.clone()))),
            Some(Field {
                name: "resv_start_op",
                value: Value::Name(x.commands().count(count)?),
                guard: self.guards.resv_start_op.clone(),
            }),
        ];

        Ok(quote! {
            static struct genl_family $(&self.record) = {
                $(for field in fields.iter().flatten() join ($['\r']) => $field)
            };
        })
    }
}

impl family::Header for Header<'_> {
    fn guard(&self) -> &Ident {
        &self.guard
    }

    fn body(&self) -> Result<Vec<c::Tokens>, Error> {
        let includes = quote! {
            #include <net/genetlink.h>
            #include <net/netlink.h>

            #include <$(&self.include)>
            $(if let Some((reply, _)) = &self.reply => #include <$reply>)
        };

        self.policies.tags(match &self.reply {
            Some(_) => reply::tags(self.family)?,
            None => vec![],
        })?;

        let headers = (!self.headers.is_empty()).then(|| {
            quote! {
                $(for header in &self.headers join ($['\r']) => #include <$header>)
            }
        });

        let handlers = self.entries.iter().flat_map(|e| e.handlers.handlers());

        Ok([includes]
            .into_iter()
            .chain(headers)
            .chain(self.policies.render())
            .chain([
                quote!(static struct genl_family $(&self.record);),
                quote!($(for handler in handlers join ($['\r']) => $(handler.prototype()))),
                table(&self.table, &self.entries),
                self.record()?,
            ])
            .chain(
                self.reply
                    .iter()
                    .flat_map(|(_, x)| x.iter().map(Message::render)),
            )
            .collect())
    }
}

pub(crate) fn render(x: &Family<'_>, settings: &Settings) -> Result<String, Error> {
    let guards = guards(settings)?;
    let include = settings.uapi(x)?;

    let spec = x.spec();

    refuse(
        || Place::Spec,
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

    let guard = Family::guard(Place::FamilyGuard, format!("{}_NL_FAMILY_H", x.upper()))?;
    let record = Ident::new(Place::Record, format!("{family}_nl_family"))?;
    let table = Ident::new(Place::Table, format!("{family}_nl_ops"))?;
    let macros = macros(x)?;

    let reply = settings
        .reply_header
        .as_ref()
        .map(|path| {
            Ok::<_, Error>((
                Include::setting("reply_header", path.clone())?,
                reply::messages(x, &record)?,
            ))
        })
        .transpose()?;

    let uapi = match uapi::header(x, false) {
        Ok(header) => header.names().collect(),
        Err(_) => macros.iter().cloned().chain(uapi::enums(x)?).collect(),
    };

    x.file(&Header {
        family: x,
        settings,
        include,
        guards,
        macros,
        uapi,
        guard,
        headers,
        policies,
        record,
        table,
        entries,
        reply,
    })
}
