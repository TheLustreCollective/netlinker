use super::handler::{Call, Handlers};
use crate::{
    family::Mode,
    policy::Policies,
    text::{Ident, Macro, Names},
};
use genco::{lang::c, prelude::*};
use netlinker_build::spec::DontValidate;

pub(super) enum Value {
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

pub(super) struct Field {
    pub(super) name: &'static str,
    pub(super) value: Value,
    pub(super) guard: Option<Macro>,
}

impl Field {
    pub(super) const fn plain(name: &'static str, value: Value) -> Self {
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

pub(super) struct Entry {
    pub(super) command: Ident,
    pub(super) flags: Vec<&'static str>,
    pub(super) skips: Vec<DontValidate>,
    pub(super) handlers: Handlers,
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
    pub(super) fn cmd(&self) -> Field {
        Field::plain("cmd", Value::Name(self.command.clone()))
    }

    pub(super) fn ops(&self, guard: Option<&Macro>) -> Vec<Field> {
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

    pub(super) fn split<'e>(
        &'e self,
        policies: &'e Policies,
    ) -> impl Iterator<Item = Vec<Field>> + 'e {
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
                    Field::plain("maxattr", Value::Name(x.maxattr.clone())),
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
