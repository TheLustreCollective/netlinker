use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Length { need: usize, have: usize },
    Width { have: usize },
    Utf8,
    Refused,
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
            Self::Refused => Error::Refused { set, attr },
            Self::TooLong { len } => Error::TooLong { set, attr, len },
        }
    }
}

pub fn convert<W, T: TryFrom<W>>(x: W) -> Result<T, Fault> {
    T::try_from(x).map_err(|_| Fault::Refused)
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { need, have } => write!(f, "length {have}, need {need}"),
            Self::Width { have } => write!(f, "length {have}, need 4 or 8"),
            Self::Utf8 => f.write_str("not UTF-8"),
            Self::Refused => f.write_str("value refused by the target type"),
            Self::TooLong { len } => write!(f, "length {len} does not fit in 16 bits"),
        }
    }
}

impl core::error::Error for Fault {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Truncated {
        set: &'static str,
        need: usize,
        have: usize,
    },
    Length {
        set: &'static str,
        attr: &'static str,
        need: usize,
        have: usize,
    },
    Width {
        set: &'static str,
        attr: &'static str,
        have: usize,
    },
    Utf8 {
        set: &'static str,
        attr: &'static str,
    },
    Refused {
        set: &'static str,
        attr: &'static str,
    },
    TooLong {
        set: &'static str,
        attr: &'static str,
        len: usize,
    },
    Unknown {
        set: &'static str,
        kind: u16,
    },
    Missing {
        set: &'static str,
        attr: &'static str,
    },
    Duplicate {
        set: &'static str,
        attr: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { set, need, have } => {
                write!(f, "{set}: truncated, need {need} bytes, have {have}")
            }
            Self::Length {
                set,
                attr,
                need,
                have,
            } => write!(f, "{set}.{attr}: length {have}, need {need}"),
            Self::Width { set, attr, have } => {
                write!(f, "{set}.{attr}: length {have}, need 4 or 8")
            }
            Self::Utf8 { set, attr } => write!(f, "{set}.{attr}: not UTF-8"),
            Self::Refused { set, attr } => {
                write!(f, "{set}.{attr}: value refused by the target type")
            }
            Self::TooLong { set, attr, len } => {
                write!(f, "{set}.{attr}: length {len} does not fit in 16 bits")
            }
            Self::Unknown { set, kind } => write!(f, "{set}: unknown attribute {kind}"),
            Self::Missing { set, attr } => write!(f, "{set}.{attr}: missing"),
            Self::Duplicate { set, attr } => write!(f, "{set}.{attr}: more than once"),
        }
    }
}

impl core::error::Error for Error {}

#[cfg(test)]
mod tests {
    use crate::{Error, Fault};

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
}
