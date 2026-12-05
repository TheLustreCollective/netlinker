use crate::{
    Error,
    family::{Family, Name, bare, lower, path, unique, unsupported},
    plain::identifier,
    policy::{Policy, policies},
};
use netlinker_build::spec::{DontValidate, OpFlag, Operation, Strict};

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) validate_guard: Option<String>,
    pub(crate) resv_start_op_guard: Option<String>,
    pub(crate) parallel_ops: bool,
}

impl Settings {
    pub(crate) const fn new() -> Self {
        Self {
            validate_guard: None,
            resv_start_op_guard: None,
            parallel_ops: false,
        }
    }
}

struct Field {
    name: &'static str,
    value: String,
    guard: Option<String>,
}

impl Field {
    const fn plain(name: &'static str, value: String) -> Self {
        Self {
            name,
            value,
            guard: None,
        }
    }

    fn render(&self, indent: &str) -> Vec<String> {
        let line = format!("{indent}.{} = {},", self.name, self.value);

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
    name: Name,
}

impl Handler {
    fn new(x: &Family<'_>, op: &Operation<Strict>, mode: Mode) -> Self {
        Self {
            mode,
            name: Name {
                place: format!("the `{}` handler of operation `{}`", mode.key(), op.name),
                c: format!(
                    "{}_nl_{}_{}",
                    lower(&x.spec().name),
                    lower(&op.name),
                    mode.handler()
                ),
            },
        }
    }

    fn prototype(&self) -> String {
        format!("static int {}({});", self.name.c, self.mode.parameters())
    }

    fn field(&self) -> Field {
        Field::plain(self.mode.handler(), self.name.c.clone())
    }
}

struct Entry {
    handlers: Vec<Handler>,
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

fn joined<T: Copy>(xs: Option<&Vec<T>>, name: fn(T) -> &'static str) -> Option<String> {
    let xs: Vec<_> = xs.into_iter().flatten().map(|x| name(*x)).collect();

    (!xs.is_empty()).then(|| xs.join(" | "))
}

fn hook(op: &Operation<Strict>, key: &str, x: Option<&String>) -> Result<Option<String>, Error> {
    x.map(|c| {
        let name = Name {
            place: format!("the `dump.{key}` of operation `{}`", op.name),
            c: c.clone(),
        };

        identifier(|| name.place.clone(), &name.c)?;

        bare(&name)?;

        Ok(name.c)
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

fn entry(
    x: &Family<'_>,
    settings: &Settings,
    op: &Operation<Strict>,
) -> Result<Option<Entry>, Error> {
    checked(op)?;

    let dump = op.dump.as_ref();
    let start = hook(op, "pre", dump.and_then(|x| x.pre.as_ref()))?;
    let done = hook(op, "post", dump.and_then(|x| x.post.as_ref()))?;

    let doit = op.r#do.as_ref().map(|_| Handler::new(x, op, Mode::Do));
    let dumpit = dump.map(|_| Handler::new(x, op, Mode::Dump));

    let validate = joined(op.dont_validate.as_ref(), validation).map(|value| Field {
        name: "validate",
        value,
        guard: settings.validate_guard.clone(),
    });

    let fields = [
        Some(Field::plain("cmd", x.commands().name(&op.name))),
        joined(op.flags.as_ref(), flag).map(|x| Field::plain("flags", x)),
        validate,
        doit.as_ref().map(Handler::field),
        start.map(|x| Field::plain("start", x)),
        dumpit.as_ref().map(Handler::field),
        done.map(|x| Field::plain("done", x)),
    ]
    .into_iter()
    .flatten()
    .collect();

    let handlers: Vec<_> = doit.into_iter().chain(dumpit).collect();

    Ok((!handlers.is_empty()).then_some(Entry { handlers, fields }))
}

fn guards(settings: &Settings) -> Result<(), Error> {
    [
        ("the validate guard", &settings.validate_guard),
        ("the resv_start_op guard", &settings.resv_start_op_guard),
    ]
    .into_iter()
    .filter_map(|(place, x)| x.as_ref().map(|x| (place, x)))
    .try_for_each(|(place, x)| identifier(|| place.to_owned(), x))
}

fn headers(x: &Family<'_>) -> Result<Vec<String>, Error> {
    x.spec()
        .kernel_family
        .iter()
        .flat_map(|k| k.headers.iter().flatten())
        .map(|h| path("kernel-family.headers", h.clone()).map(|h| format!("#include <{h}>")))
        .collect()
}

fn braced(open: String, body: impl IntoIterator<Item = String>, close: &str) -> Vec<String> {
    [open]
        .into_iter()
        .chain(body)
        .chain([close.to_owned()])
        .collect()
}

fn table(name: &Name, entries: &[Entry]) -> Vec<String> {
    let entries = entries.iter().flat_map(|e| {
        braced(
            "\t{".to_owned(),
            e.fields.iter().flat_map(|f| f.render("\t\t")),
            "\t},",
        )
    });

    braced(
        format!("static const struct genl_ops {}[] = {{", name.c),
        entries,
        "};",
    )
}

fn record(x: &Family<'_>, settings: &Settings, name: &Name, table: &Name) -> Vec<String> {
    let family = x.upper();

    let fields = [
        Some(Field::plain("name", format!("{family}_FAMILY_NAME"))),
        Some(Field::plain("version", format!("{family}_FAMILY_VERSION"))),
        Some(Field::plain("module", "THIS_MODULE".to_owned())),
        settings
            .parallel_ops
            .then(|| Field::plain("parallel_ops", "true".to_owned())),
        Some(Field::plain("ops", table.c.clone())),
        Some(Field::plain("n_ops", format!("ARRAY_SIZE({})", table.c))),
        Some(Field {
            name: "resv_start_op",
            value: x.commands().count(),
            guard: settings.resv_start_op_guard.clone(),
        }),
    ];

    braced(
        format!("static struct genl_family {} = {{", name.c),
        fields.iter().flatten().flat_map(|f| f.render("\t")),
        "};",
    )
}

fn entries(x: &Family<'_>, settings: &Settings) -> Result<Vec<Entry>, Error> {
    let entries = x
        .spec()
        .operations
        .list
        .iter()
        .filter_map(|op| entry(x, settings, op).transpose())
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
    guards(settings)?;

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
    let entries = entries(x, settings)?;
    let policies = policies(x)?;
    let family = lower(&spec.name);

    let guard = Name {
        place: "the include guard of the family header".to_owned(),
        c: format!("_{}_NL_FAMILY_H", x.upper()),
    };

    let record_name = Name {
        place: "the family record".to_owned(),
        c: format!("{family}_nl_family"),
    };

    let table_name = Name {
        place: "the operation table".to_owned(),
        c: format!("{family}_nl_ops"),
    };

    let handlers = entries.iter().flat_map(|e| &e.handlers);

    unique(
        [guard.clone()]
            .into_iter()
            .chain(policies.iter().map(|p| p.name.clone()))
            .chain([record_name.clone(), table_name.clone()])
            .chain(handlers.clone().map(|h| h.name.clone())),
    )?;

    let includes = [
        vec![
            "#include <net/genetlink.h>".to_owned(),
            "#include <net/netlink.h>".to_owned(),
        ],
        vec![format!("#include <{}>", x.header)],
    ];

    let blocks = includes
        .into_iter()
        .chain((!headers.is_empty()).then_some(headers))
        .chain(policies.iter().map(Policy::render))
        .chain([
            vec![format!("static struct genl_family {};", record_name.c)],
            handlers.map(Handler::prototype).collect(),
            table(&table_name, &entries),
            record(x, settings, &record_name, &table_name),
        ]);

    Ok(x.file(&guard.c, blocks))
}
