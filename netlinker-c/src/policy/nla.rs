use crate::policy::limit::Int;
use genco::{lang::c, prelude::*};
use netlinker_build::spec::{AttrType, ByteOrder};
use std::fmt;

#[derive(Clone, Copy)]
pub(crate) enum Nla {
    Be16,
    Be32,
    U8,
    U16,
    U32,
    U64,
    Uint,
    S8,
    S16,
    S32,
    S64,
    Sint,
    NulString,
    Binary,
    Flag,
    Nested,
}

impl Nla {
    pub(crate) const fn signed(self) -> bool {
        matches!(
            self,
            Self::S8 | Self::S16 | Self::S32 | Self::S64 | Self::Sint
        )
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Be16 => "NLA_BE16",
            Self::Be32 => "NLA_BE32",
            Self::U8 => "NLA_U8",
            Self::U16 => "NLA_U16",
            Self::U32 => "NLA_U32",
            Self::U64 => "NLA_U64",
            Self::Uint => "NLA_UINT",
            Self::S8 => "NLA_S8",
            Self::S16 => "NLA_S16",
            Self::S32 => "NLA_S32",
            Self::S64 => "NLA_S64",
            Self::Sint => "NLA_SINT",
            Self::NulString => "NLA_NUL_STRING",
            Self::Binary => "NLA_BINARY",
            Self::Flag => "NLA_FLAG",
            Self::Nested => "NLA_NESTED",
        }
    }
}

impl fmt::Display for Nla {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FormatInto<C> for Nla {
    fn format_into(self, tokens: &mut c::Tokens) {
        tokens.append(self.to_string());
    }
}

pub(crate) const fn scalar(x: AttrType, order: Option<ByteOrder>) -> Option<(Nla, Int)> {
    match (x, order) {
        (AttrType::U16, Some(ByteOrder::BigEndian)) => Some((Nla::Be16, Int::U16)),
        (AttrType::U32, Some(ByteOrder::BigEndian)) => Some((Nla::Be32, Int::U32)),
        (_, Some(_)) => None,
        (AttrType::U8, None) => Some((Nla::U8, Int::U8)),
        (AttrType::U16, None) => Some((Nla::U16, Int::U16)),
        (AttrType::U32, None) => Some((Nla::U32, Int::U32)),
        (AttrType::U64, None) => Some((Nla::U64, Int::U64)),
        (AttrType::Uint, None) => Some((Nla::Uint, Int::U64)),
        (AttrType::S8, None) => Some((Nla::S8, Int::S8)),
        (AttrType::S16, None) => Some((Nla::S16, Int::S16)),
        (AttrType::S32, None) => Some((Nla::S32, Int::S32)),
        (AttrType::S64, None) => Some((Nla::S64, Int::S64)),
        (AttrType::Sint, None) => Some((Nla::Sint, Int::S64)),
        (_, None) => None,
    }
}
