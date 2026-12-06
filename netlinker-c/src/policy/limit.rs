use crate::family::Bounds;

#[derive(Clone, Copy)]
pub(crate) enum Int {
    U8,
    U16,
    U32,
    U64,
    S8,
    S16,
    S32,
    S64,
}

const INTS: [Int; 8] = [
    Int::U8,
    Int::U16,
    Int::U32,
    Int::U64,
    Int::S8,
    Int::S16,
    Int::S32,
    Int::S64,
];

impl Int {
    const fn key(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::S8 => "s8",
            Self::S16 => "s16",
            Self::S32 => "s32",
            Self::S64 => "s64",
        }
    }

    const fn bits(self) -> u32 {
        match self {
            Self::U8 | Self::S8 => 8,
            Self::U16 | Self::S16 => 16,
            Self::U32 | Self::S32 => 32,
            Self::U64 | Self::S64 => 64,
        }
    }

    const fn signed(self) -> bool {
        matches!(self, Self::S8 | Self::S16 | Self::S32 | Self::S64)
    }

    pub(crate) const fn bounds(self) -> Bounds {
        let bits = self.bits();

        match self.signed() {
            true => Bounds {
                min: -(1 << (bits - 1)),
                max: (1 << (bits - 1)) - 1,
            },
            false => Bounds {
                min: 0,
                max: (1 << bits) - 1,
            },
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum End {
    Min,
    Max,
}

impl End {
    const fn key(self) -> &'static str {
        match self {
            Self::Min => "min",
            Self::Max => "max",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Limit {
    pub(crate) int: Int,
    pub(crate) end: End,
}

impl Limit {
    pub(crate) fn named(name: &str) -> Option<Self> {
        INTS.into_iter()
            .flat_map(|int| [End::Min, End::Max].map(|end| Self { int, end }))
            .find(|x| format!("{}-{}", x.int.key(), x.end.key()) == name)
    }

    pub(crate) const fn value(self) -> i128 {
        let bounds = self.int.bounds();

        match self.end {
            End::Min => bounds.min,
            End::Max => bounds.max,
        }
    }

    pub(crate) fn kernel(self) -> String {
        match (self.int.signed(), self.end) {
            (false, End::Min) => "0".to_owned(),
            _ => format!("{}_{}", self.int.key(), self.end.key()).to_uppercase(),
        }
    }

    pub(crate) fn user(self) -> String {
        let bits = self.int.bits();

        match (self.int.signed(), self.end) {
            (false, End::Min) => "0".to_owned(),
            (false, End::Max) => format!("UINT{bits}_MAX"),
            (true, end) => format!("INT{bits}_{}", end.key().to_uppercase()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::policy::limit::Limit;

    #[test]
    fn the_largest_u64_is_two_to_the_64_less_one() {
        assert_eq!(
            Limit::named("u64-max").map(Limit::value),
            Some(u64::MAX.into())
        );
    }

    #[test]
    fn the_smallest_s64_is_the_smallest_i64() {
        assert_eq!(
            Limit::named("s64-min").map(Limit::value),
            Some(i64::MIN.into())
        );
    }

    #[test]
    fn a_name_of_no_fixed_width_type_is_no_limit() {
        assert!(Limit::named("u24-max").is_none());
    }
}
