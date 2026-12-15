use core::str::Utf8Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("length {have}, need {need}")]
    Length { need: usize, have: usize },
    #[error("length {have}, need 4 or 8")]
    Width { have: usize },
    #[error("not UTF-8 at byte {}", .0.valid_up_to())]
    Utf8(#[source] Utf8Error),
    #[error("a zero byte at byte {at}, before the end of the string")]
    Nul { at: usize },
    #[error("no zero byte at the end of the string")]
    Unterminated,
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
            Self::Utf8(source) => Error::Utf8 { set, attr, source },
            Self::Nul { at } => Error::Nul { set, attr, at },
            Self::Unterminated => Error::Unterminated { set, attr },
            Self::Refused { value } => Error::Refused { set, attr, value },
            Self::TooLong { len } => Error::TooLong { set, attr, len },
        }
    }
}

pub fn convert<W: Copy + Into<i128>, T: TryFrom<W>>(x: W) -> Result<T, Fault> {
    T::try_from(x).map_err(|_| Fault::Refused { value: x.into() })
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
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
    #[error("{set}.{attr}: not UTF-8 at byte {}", .source.valid_up_to())]
    Utf8 {
        set: &'static str,
        attr: &'static str,
        source: Utf8Error,
    },
    /// A string with a zero byte before its end, which a C reader cannot hold.
    #[error("{set}.{attr}: a zero byte at byte {at}, before the end of the string")]
    Nul {
        set: &'static str,
        attr: &'static str,
        at: usize,
    },
    /// A string with no zero byte at its end, which a C reader refuses. The
    /// spec switch `checks: { unterminated-ok: true }` lets the reader of an
    /// attribute take it.
    #[error("{set}.{attr}: no zero byte at the end of the string")]
    Unterminated {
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
    /// A record of a `one_of` set has `present` of its attributes, not exactly 1.
    #[error("{set}: {present} attributes present, need exactly 1")]
    OneOf { set: &'static str, present: usize },
    /// The kernel answered with a negative errno, and with a text when it gave one.
    /// A dump can fail after its records began, so `place` tells that from a refusal.
    #[error("{}: errno {errno}{}", said(*place), text(message.as_deref()))]
    Kernel {
        errno: i32,
        message: Option<String>,
        place: Place,
    },
    /// The kernel answered the family lookup with `ENOENT`: it has no family of
    /// this name, for example because its module is not loaded. A later request
    /// looks the family up again.
    #[error("the kernel has no generic netlink family `{name}`")]
    NoFamily { name: &'static str },
    /// The transport failed. `errno` is the OS error when there is one.
    #[error("transport: {kind}{}", os(*errno))]
    Transport {
        kind: std::io::ErrorKind,
        errno: Option<i32>,
    },
    /// The kernel set the interrupted flag: the records of the dump may be inconsistent.
    /// The dump does not end: the next call gives the flagged message.
    #[error("the dump changed while it ran: start it again")]
    Interrupted,
    /// Nothing was queued for a `do` when its send returned. The kernel runs
    /// the handler of a `do` inside the send, so its handler returned with no
    /// reply, no error and no ACK: a kernel bug.
    #[error("the kernel sent no answer to the request")]
    NoReply,
    /// A message of the answer has a wrong sequence number: neither the one of
    /// the request, nor 0 (a notification), nor the one of an answer that
    /// [`crate::RawReplies::end`] left. The client reads on to the end of the
    /// answer, so the next request is in step.
    #[error("netlink message with the wrong sequence number {seq}, not {expected} of the request")]
    WrongSequence { seq: u32, expected: u32 },
    /// A message type that the request does not expect, such as the end of a dump in a `do`.
    #[error("netlink message type {kind} was not expected here")]
    Unexpected { kind: u16 },
    /// The socket transport was opened outside a Tokio runtime.
    #[error("the socket transport needs a Tokio runtime")]
    NoRuntime,
    #[cfg(all(feature = "transport", target_os = "linux"))]
    #[error("another socket holds port {port}")]
    PortInUse { port: u32 },
    /// The request is longer than the 32-bit length of a netlink message.
    #[error("a request of {len} bytes does not fit in a netlink message")]
    Oversize { len: usize },
    #[cfg(feature = "replay")]
    /// The bytes do not start with the magic of a capture.
    #[error("the bytes are not a netlink capture")]
    Magic,
    #[cfg(feature = "replay")]
    /// A capture in a format version that this crate does not read.
    #[error("capture format version {version} is not known")]
    CaptureVersion { version: u8 },
    #[cfg(feature = "replay")]
    /// A capture entry with a direction byte other than 1 (sent) or 2 (received).
    #[error("capture entry at byte {at}: direction {byte} is not known")]
    Direction { at: usize, byte: u8 },
    #[cfg(feature = "replay")]
    /// A live request that is not the recorded one. `at` is the first byte that
    /// differs, in the two whole datagrams.
    #[error("the request differs from the recorded request at byte {at}")]
    Diverged {
        at: usize,
        recorded: Vec<u8>,
        live: Vec<u8>,
    },
    #[cfg(feature = "record")]
    /// The sink of a recording failed. `errno` is the OS error when there is one.
    #[error("capture sink: {kind}{}", os(*errno))]
    Sink {
        kind: std::io::ErrorKind,
        errno: Option<i32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    ErrorMessage,
    DumpEnd,
}

const fn said(x: Place) -> &'static str {
    match x {
        Place::ErrorMessage => "the kernel refused the request",
        Place::DumpEnd => "the kernel ended the dump with an error",
    }
}

fn text(x: Option<&str>) -> String {
    x.map(|x| format!(", {x}")).unwrap_or_default()
}

fn os(x: Option<i32>) -> String {
    x.map(|x| format!(", errno {x}")).unwrap_or_default()
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Transport {
            kind: e.kind(),
            errno: e.raw_os_error(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, Fault, Place, convert};
    use core::str::Utf8Error;
    use test_case::test_case;

    fn not_utf8(x: &[u8]) -> Utf8Error {
        core::str::from_utf8(x).unwrap_err()
    }

    fn bad() -> Utf8Error {
        not_utf8(b"ab\xffcd")
    }

    #[test]
    fn a_utf8_fault_names_the_attribute_and_the_byte() {
        let x = Fault::Utf8(bad()).at("import", "name");

        assert_eq!(x.to_string(), "import.name: not UTF-8 at byte 2");
    }

    #[test]
    fn a_nul_fault_names_the_attribute_and_the_byte() {
        let x = Fault::Nul { at: 2 }.at("import", "name");

        assert_eq!(
            x.to_string(),
            "import.name: a zero byte at byte 2, before the end of the string"
        );
    }

    #[test]
    fn an_unterminated_fault_names_the_attribute() {
        let x = Fault::Unterminated.at("import", "name");

        assert_eq!(
            x.to_string(),
            "import.name: no zero byte at the end of the string"
        );
    }

    #[test]
    fn a_utf8_error_keeps_its_source() {
        let x = Fault::Utf8(bad()).at("import", "name");

        assert_eq!(
            std::error::Error::source(&x).and_then(|x| x.downcast_ref::<Utf8Error>()),
            Some(&bad())
        );
    }

    #[test]
    fn a_fault_at_an_attribute_names_it() {
        let x = Fault::Length { need: 4, have: 2 }.at("import", "state");

        assert_eq!(x.to_string(), "import.state: length 2, need 4");
    }

    #[test]
    fn an_unknown_attribute_names_its_set_and_kind() {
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
    fn a_one_of_error_names_its_set_and_the_count() {
        let x = Error::OneOf {
            set: "route",
            present: 2,
        };

        assert_eq!(x.to_string(), "route: 2 attributes present, need exactly 1");
    }

    #[test]
    fn a_refused_value_is_named_in_the_message() {
        let x = convert::<u64, u8>(u64::MAX).map_err(|x| x.at("import", "state"));

        assert_eq!(
            x.map_err(|x| x.to_string()),
            Err("import.state: the target type refuses the value 18446744073709551615".into())
        );
    }

    #[test_case(Place::ErrorMessage, None, "the kernel refused the request: errno 2" ; "an error message with no text")]
    #[test_case(Place::ErrorMessage, Some("no such zone"), "the kernel refused the request: errno 2, no such zone" ; "an error message with a text")]
    #[test_case(Place::DumpEnd, None, "the kernel ended the dump with an error: errno 2" ; "a dump end with no text")]
    #[test_case(Place::DumpEnd, Some("bad filter"), "the kernel ended the dump with an error: errno 2, bad filter" ; "a dump end with a text")]
    fn a_kernel_error_shows_its_place_its_errno_and_the_text_when_it_came(
        place: Place,
        message: Option<&str>,
        shown: &str,
    ) {
        let x = Error::Kernel {
            errno: 2,
            message: message.map(str::to_owned),
            place,
        };

        assert_eq!(x.to_string(), shown);
    }

    #[test]
    fn a_missing_family_is_named_in_the_message() {
        let x = Error::NoFamily { name: "gadget" };

        assert_eq!(
            x.to_string(),
            "the kernel has no generic netlink family `gadget`"
        );
    }

    #[test]
    fn an_io_error_keeps_its_os_errno() {
        const ENOBUFS: i32 = 105;

        let x = Error::from(std::io::Error::from_raw_os_error(ENOBUFS));

        assert!(matches!(
            x,
            Error::Transport {
                errno: Some(ENOBUFS),
                ..
            }
        ));
    }

    #[test]
    fn an_io_error_with_no_os_errno_shows_its_kind() {
        let x = Error::from(std::io::Error::from(std::io::ErrorKind::BrokenPipe));

        assert_eq!(x.to_string(), "transport: broken pipe");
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
