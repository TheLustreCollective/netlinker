#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("length {have}, need {need}")]
    Length { need: usize, have: usize },
    #[error("length {have}, need 4 or 8")]
    Width { have: usize },
    #[error("not UTF-8")]
    Utf8,
    #[error("the target type refuses the value {value}")]
    Refused { value: i128 },
    #[error("length {len} does not fit in 16 bits")]
    TooLong { len: usize },
}

impl Fault {
    pub const fn at(self, set: &'static str, attr: &'static str) -> Error {
        match self {
            Self::Length { need, have } => Error::Length {
                set,
                attr,
                need,
                have,
            },
            Self::Width { have } => Error::Width { set, attr, have },
            Self::Utf8 => Error::Utf8 { set, attr },
            Self::Refused { value } => Error::Refused { set, attr, value },
            Self::TooLong { len } => Error::TooLong { set, attr, len },
        }
    }
}

pub fn convert<W: Copy + Into<i128>, T: TryFrom<W>>(x: W) -> Result<T, Fault> {
    T::try_from(x).map_err(|_| Fault::Refused { value: x.into() })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{set}: truncated, need {need} bytes, have {have}")]
    Truncated {
        set: &'static str,
        need: usize,
        have: usize,
    },
    #[error("{set}.{attr}: length {have}, need {need}")]
    Length {
        set: &'static str,
        attr: &'static str,
        need: usize,
        have: usize,
    },
    #[error("{set}.{attr}: length {have}, need 4 or 8")]
    Width {
        set: &'static str,
        attr: &'static str,
        have: usize,
    },
    #[error("{set}.{attr}: not UTF-8")]
    Utf8 {
        set: &'static str,
        attr: &'static str,
    },
    #[error("{set}.{attr}: the target type refuses the value {value}")]
    Refused {
        set: &'static str,
        attr: &'static str,
        value: i128,
    },
    #[error("{set}.{attr}: length {len} does not fit in 16 bits")]
    TooLong {
        set: &'static str,
        attr: &'static str,
        len: usize,
    },
    #[error("{set}: unknown attribute {kind}")]
    Unknown { set: &'static str, kind: u16 },
    #[error("{set}.{attr}: missing")]
    Missing {
        set: &'static str,
        attr: &'static str,
    },
    #[error("{set}.{attr}: more than once")]
    Duplicate {
        set: &'static str,
        attr: &'static str,
    },
}

#[cfg(test)]
mod tests {
    use crate::{Error, Fault, convert};

    #[test]
    fn a_fault_at_an_attribute_names_it() {
        let x = Fault::Length { need: 4, have: 2 }.at("import", "state");

        assert_eq!(x.to_string(), "import.state: length 2, need 4");

        assert_eq!(
            Error::Unknown {
                set: "import",
                kind: 7,
            }
            .to_string(),
            "import: unknown attribute 7"
        );
    }

    #[test]
    fn a_refused_value_is_named_in_the_message() {
        let x = convert::<u64, u8>(u64::MAX).map_err(|x| x.at("import", "state"));

        assert_eq!(
            x.map_err(|x| x.to_string()),
            Err("import.state: the target type refuses the value 18446744073709551615".into())
        );
    }

    #[test]
    fn a_refused_negative_value_keeps_its_sign() {
        assert_eq!(
            convert::<i64, u64>(i64::MIN),
            Err(Fault::Refused {
                value: i128::from(i64::MIN)
            })
        );
    }
}
