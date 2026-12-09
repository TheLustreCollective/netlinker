use super::entry::{Field, Value};
use crate::{
    Error,
    family::{Family, Mode, lower},
    place::Place,
    text::{Ident, Names},
};
use genco::{lang::c, prelude::*};
use netlinker_build::spec::{Operation, Strict};
use std::iter;

impl Mode {
    const fn handler(self) -> &'static str {
        match self {
            Self::Do => "doit",
            Self::Dump => "dumpit",
        }
    }

    const fn hooks(self) -> [&'static str; 2] {
        match self {
            Self::Do => ["pre_doit", "post_doit"],
            Self::Dump => ["start", "done"],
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

    fn field(&self) -> Field {
        Field::plain(self.mode.handler(), Value::Name(self.name.clone()))
    }
}

impl Names for Handler {
    fn names(&self) -> impl Iterator<Item = Ident> {
        [self.name.clone()].into_iter()
    }
}

pub(super) struct Call {
    pub(super) handler: Handler,
    pub(super) pre: Option<Ident>,
    pub(super) post: Option<Ident>,
}

impl Call {
    pub(super) const fn mode(&self) -> Mode {
        self.handler.mode
    }

    pub(super) fn hooks(&self) -> impl Iterator<Item = &Ident> {
        self.pre.iter().chain(&self.post)
    }

    pub(super) fn fields(&self) -> impl Iterator<Item = Field> {
        let [pre, post] = self.mode().hooks();
        let named = |x: &Option<Ident>, name| x.clone().map(|x| Field::plain(name, Value::Name(x)));

        [
            named(&self.pre, pre),
            Some(self.handler.field()),
            named(&self.post, post),
        ]
        .into_iter()
        .flatten()
    }
}

pub(super) enum Handlers {
    Do(Call),
    Dump(Call),
    Both(Call, Box<Call>),
}

impl Handlers {
    pub(super) fn new(doit: Option<Call>, dump: Option<Call>) -> Option<Self> {
        match (doit, dump) {
            (Some(doit), Some(dump)) => Some(Self::Both(doit, Box::new(dump))),
            (Some(doit), None) => Some(Self::Do(doit)),
            (None, Some(dump)) => Some(Self::Dump(dump)),
            (None, None) => None,
        }
    }

    pub(super) fn calls(&self) -> impl Iterator<Item = &Call> {
        let (first, second) = match self {
            Self::Do(x) | Self::Dump(x) => (x, None),
            Self::Both(doit, dump) => (doit, Some(dump.as_ref())),
        };

        iter::once(first).chain(second)
    }

    pub(super) fn handlers(&self) -> impl Iterator<Item = &Handler> {
        self.calls().map(|x| &x.handler)
    }
}
