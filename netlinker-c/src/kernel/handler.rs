use super::{Field, Value};
use crate::{
    Error,
    family::{Family, Mode, lower},
    place::Place,
    text::{Ident, Names},
};
use genco::{lang::c, prelude::*};
use netlinker_build::spec::{Operation, Strict};

impl Mode {
    const fn handler(self) -> &'static str {
        match self {
            Self::Do => "doit",
            Self::Dump => "dumpit",
        }
    }
}

pub(super) struct Handler {
    mode: Mode,
    name: Ident,
}

impl Handler {
    pub(super) fn new(x: &Family<'_>, op: &Operation<Strict>, mode: Mode) -> Result<Self, Error> {
        Ok(Self {
            mode,
            name: Ident::new(
                Place::Handler(mode, op.name.clone()),
                format!(
                    "{}_nl_{}_{}",
                    lower(&x.spec().name),
                    lower(&op.name),
                    mode.handler()
                ),
            )?,
        })
    }

    pub(super) fn prototype(&self) -> c::Tokens {
        quote! {
            static int $(&self.name)($(match self.mode {
                Mode::Do => { struct sk_buff *skb, struct genl_info *info }
                Mode::Dump => { struct sk_buff *skb, struct netlink_callback *cb }
            }));
        }
    }

    pub(super) fn field(&self) -> Field {
        Field::plain(self.mode.handler(), Value::Name(self.name.clone()))
    }
}

impl Names for Handler {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}

pub(super) struct Dump {
    pub(super) handler: Handler,
    pub(super) start: Option<Ident>,
    pub(super) done: Option<Ident>,
}

impl Dump {
    pub(super) fn hooks(&self) -> impl Iterator<Item = &Ident> {
        self.start.iter().chain(&self.done)
    }
}

pub(super) enum Handlers {
    Do(Handler),
    Dump(Dump),
    Both(Handler, Dump),
}

impl Handlers {
    pub(super) fn new(doit: Option<Handler>, dump: Option<Dump>) -> Option<Self> {
        match (doit, dump) {
            (Some(doit), Some(dump)) => Some(Self::Both(doit, dump)),
            (Some(doit), None) => Some(Self::Do(doit)),
            (None, Some(dump)) => Some(Self::Dump(dump)),
            (None, None) => None,
        }
    }

    pub(super) const fn doit(&self) -> Option<&Handler> {
        match self {
            Self::Do(x) | Self::Both(x, _) => Some(x),
            Self::Dump(_) => None,
        }
    }

    pub(super) const fn dump(&self) -> Option<&Dump> {
        match self {
            Self::Dump(x) | Self::Both(_, x) => Some(x),
            Self::Do(_) => None,
        }
    }

    pub(super) fn handlers(&self) -> impl Iterator<Item = &Handler> {
        self.doit()
            .into_iter()
            .chain(self.dump().map(|x| &x.handler))
    }
}
