use crate::{
    policy::{limit::Limit, nla::Nla},
    text::Ident,
};
use genco::{lang::c, prelude::*};

pub(crate) enum Bound {
    Int(i64),
    Name(Ident),
    Limit(Limit),
}

impl Bound {
    fn text(&self, limit: fn(Limit) -> String) -> String {
        match self {
            Self::Int(x) => x.to_string(),
            Self::Name(x) => x.to_string(),
            Self::Limit(x) => limit(*x),
        }
    }

    fn kernel(&self) -> String {
        self.text(Limit::kernel)
    }

    pub(crate) fn user(&self) -> String {
        self.text(Limit::user)
    }
}

impl FormatInto<C> for &Bound {
    fn format_into(self, tokens: &mut c::Tokens) {
        tokens.append(self.kernel());
    }
}

pub(crate) struct Record {
    pub(super) nla: Nla,
    pub(super) name: Ident,
    pub(super) min: Bound,
    pub(super) max: Bound,
}

impl Record {
    const fn suffix(&self) -> &'static str {
        match self.nla.signed() {
            true => "LL",
            false => "ULL",
        }
    }

    fn text(&self, bound: &Bound, limit: fn(Limit) -> String) -> String {
        match bound {
            Bound::Int(x) => format!("{x}{}", self.suffix()),
            _ => bound.text(limit),
        }
    }

    pub(crate) fn user(&self) -> [String; 2] {
        [&self.min, &self.max].map(|x| self.text(x, Limit::user))
    }

    const fn kind(&self) -> &'static str {
        match self.nla.signed() {
            true => "netlink_range_validation_signed",
            false => "netlink_range_validation",
        }
    }

    pub(super) const fn macro_name(&self) -> &'static str {
        match self.nla.signed() {
            true => "NLA_POLICY_FULL_RANGE_SIGNED",
            false => "NLA_POLICY_FULL_RANGE",
        }
    }

    pub(super) fn key(&self) -> String {
        format!(
            "{} {} {} {}",
            self.nla,
            self.name,
            self.min.kernel(),
            self.max.kernel()
        )
    }

    pub(super) fn render(&self) -> c::Tokens {
        quote! {
            static const struct $(self.kind()) $(&self.name) = {
                .min = $(self.text(&self.min, Limit::kernel)),
                .max = $(self.text(&self.max, Limit::kernel)),
            };
        }
    }
}
