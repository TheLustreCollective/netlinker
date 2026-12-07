mod handler;

use crate::{
    Error,
    family::{self, BYTE, Family, Mode, first_present, lower, unsupported},
    place::Place,
    policy::{Policies, Size, policies},
    reply::{self, Message},
    text::{Ident, Include, Macro, Names},
    uapi,
};
use genco::{lang::c, prelude::*};
use handler::{Call, Handler, Handlers};
use netlinker_build::{
    resolve::Kind,
    spec::{DontValidate, OpFlag, Operation, Strict},
};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub(crate) enum Split {
    Off,
    On,
    Guarded(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) split: Split,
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
            split: Split::Off,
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
    command: Ident,
    flags: Vec<&'static str>,
    skips: Vec<DontValidate>,
    handlers: Handlers,
}

impl Names for Entry {
    fn names(&self) -> impl Iterator<Item = Ident> {
        self.handlers.handlers().flat_map(Names::names)
    }
}

const fn applies(x: DontValidate, mode: Mode) -> bool {
    match (x, mode) {
        (DontValidate::Strict, Mode::Do)
        | (DontValidate::Dump | DontValidate::DumpStrict, Mode::Dump) => true,
        (DontValidate::Strict, Mode::Dump)
        | (DontValidate::Dump | DontValidate::DumpStrict, Mode::Do) => false,
    }
}

const fn capability(x: Mode) -> &'static str {
    match x {
        Mode::Do => "GENL_CMD_CAP_DO",
        Mode::Dump => "GENL_CMD_CAP_DUMP",
    }
}

impl Entry {
    fn cmd(&self) -> Field {
        Field::plain("cmd", Value::Name(self.command.clone()))
    }

    fn ops(&self, guard: Option<&Macro>) -> Vec<Field> {
        let flags = (!self.flags.is_empty())
            .then(|| Field::plain("flags", Value::Joined(self.flags.clone())));

        let validate = joined(Some(&self.skips), validation).map(|value| Field {
            name: "validate",
            value,
            guard: guard.cloned(),
        });

        [Some(self.cmd()), flags, validate]
            .into_iter()
            .flatten()
            .chain(self.handlers.calls().flat_map(Call::fields))
            .collect()
    }

    fn split<'e>(&'e self, policies: &'e Policies) -> impl Iterator<Item = Vec<Field>> + 'e {
        self.handlers.calls().map(move |call| {
            let mode = call.mode();

            let skips: Vec<_> = self
                .skips
                .iter()
                .copied()
                .filter(|x| applies(*x, mode))
                .collect();
            let validate = joined(Some(&skips), validation).map(|x| Field::plain("validate", x));

            let policy = policies.request(&self.command, mode).map(|x| {
                [
                    Field::plain("policy", Value::Name(x.name.clone())),
                    Field::plain("maxattr", Value::Name(x.max().clone())),
                ]
            });

            let flags = self
                .flags
                .iter()
                .copied()
                .chain([capability(mode)])
                .collect();

            [Some(self.cmd()), validate]
                .into_iter()
                .flatten()
                .chain(call.fields())
                .chain(policy.into_iter().flatten())
                .chain([Field::plain("flags", Value::Joined(flags))])
                .collect()
        })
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
    mode: Mode,
    key: &'static str,
    x: Option<&String>,
) -> Result<Option<Ident>, Error> {
    x.map(|c| Ident::new(Place::Hook(mode, key, op.name.clone()), lower(c)))
        .transpose()
}

fn checked(op: &Operation<Strict>, split: &Split) -> Result<(), Error> {
    let place = || Place::Operation(op.name.clone());
    let genl_ops = !matches!(split, Split::On);

    let hooked = genl_ops
        && op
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

    match genl_ops && requested && !skipped {
        true => Err(Error::Unvalidated {
            place: place().to_string(),
        }),
        false => Ok(()),
    }
}

enum Layout {
    Ops,
    Split,
    Guarded(Macro),
}

struct Guards {
    validate: Option<Macro>,
    resv_start_op: Option<Macro>,
    layout: Layout,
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
        layout: match &settings.split {
            Split::Off => Layout::Ops,
            Split::On => Layout::Split,
            Split::Guarded(x) => Layout::Guarded(Macro::new(&Place::Setting("split_ops"), x)?),
        },
    })
}

fn call(x: &Family<'_>, op: &Operation<Strict>, mode: Mode) -> Result<Option<Call>, Error> {
    let sub = match mode {
        Mode::Do => op.r#do.as_ref(),
        Mode::Dump => op.dump.as_ref(),
    };

    sub.map(|sub| {
        Ok(Call {
            pre: hook(op, mode, "pre", sub.pre.as_ref())?,
            handler: Handler::new(x, op, mode)?,
            post: hook(op, mode, "post", sub.post.as_ref())?,
        })
    })
    .transpose()
}

fn entry(x: &Family<'_>, split: &Split, op: &Operation<Strict>) -> Result<Option<Entry>, Error> {
    checked(op, split)?;

    let doit = call(x, op, Mode::Do)?;
    let dump = call(x, op, Mode::Dump)?;

    let command = x
        .commands()
        .name(Place::Operation(op.name.clone()), &op.name)?;

    Ok(Handlers::new(doit, dump).map(|handlers| Entry {
        command,
        flags: op.flags.iter().flatten().map(|x| flag(*x)).collect(),
        skips: op.dont_validate.iter().flatten().copied().collect(),
        handlers,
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

fn rows(kind: &str, name: &Ident, rows: &[Vec<Field>]) -> c::Tokens {
    quote! {
        static const struct $kind $name[] = {
            $(for row in rows join ($['\r']) =>
            {
                $(for field in row join ($['\r']) => $field)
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

fn entries(x: &Family<'_>, split: &Split) -> Result<Vec<Entry>, Error> {
    let entries = x
        .resolved
        .operations()
        .filter(|op| op.kind() != Kind::Event)
        .filter_map(|op| entry(x, split, op.spec).transpose())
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
                    .flat_map(|e| e.handlers.calls())
                    .flat_map(Call::hooks)
                    .filter(move |x| hooks.insert(x.to_string()))
                    .cloned(),
            )
    }
}

fn either(guard: &Macro, then: &c::Tokens, otherwise: &c::Tokens) -> c::Tokens {
    quote! {
        #ifdef $guard
        $then
        #else
        $otherwise
        #endif
    }
}

impl Header<'_> {
    fn ops(&self) -> c::Tokens {
        let ops: Vec<_> = self
            .entries
            .iter()
            .map(|e| e.ops(self.guards.validate.as_ref()))
            .collect();

        rows("genl_ops", &self.table, &ops)
    }

    fn split(&self) -> Result<c::Tokens, Error> {
        let split: Vec<_> = self
            .entries
            .iter()
            .flat_map(|e| e.split(&self.policies))
            .collect();

        let place = || Place::Count(Box::new(Place::Table));

        let count = i64::try_from(split.len())
            .map_err(|_| unsupported(place(), "a split table of this length"))?;

        BYTE.check(place(), "`.n_split_ops`", count)?;

        Ok(rows("genl_split_ops", &self.table, &split))
    }

    fn table(&self) -> Result<c::Tokens, Error> {
        Ok(match &self.guards.layout {
            Layout::Ops => self.ops(),
            Layout::Split => self.split()?,
            Layout::Guarded(guard) => either(guard, &self.split()?, &self.ops()),
        })
    }

    fn members(&self) -> c::Tokens {
        let pair = |ops: &'static str, count: &'static str| {
            let fields = [
                Field::plain(ops, Value::Name(self.table.clone())),
                Field::plain(count, Value::Size(self.table.clone())),
            ];

            quote!($(for field in &fields join ($['\r']) => $field))
        };

        let ops = pair("ops", "n_ops");
        let split = pair("split_ops", "n_split_ops");

        match &self.guards.layout {
            Layout::Ops => ops,
            Layout::Split => split,
            Layout::Guarded(guard) => either(guard, &split, &ops),
        }
    }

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
        ];

        let resv = Field {
            name: "resv_start_op",
            value: Value::Name(x.commands().count(count)?),
            guard: self.guards.resv_start_op.clone(),
        };

        Ok(quote! {
            static struct genl_family $(&self.record) = {
                $(for field in fields.iter().flatten() join ($['\r']) => $field)
                $(self.members())
                $(&resv)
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
                self.table()?,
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
    let entries = entries(x, &settings.split)?;

    let policies = policies(
        x,
        match settings.split {
            Split::Off => Size::Set,
            Split::On | Split::Guarded(_) => Size::Request,
        },
    )?;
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
