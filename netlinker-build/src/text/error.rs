use core::fmt;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Capture(#[from] netlinker::Error),
    #[error("spec of family `{family}`: {source}")]
    Spec {
        family: String,
        #[source]
        source: crate::Error,
    },
    #[error("{message}")]
    Parse { message: String },
    #[error("the text does not start with `netlinker-capture: 1`")]
    Header,
    #[error("version {version} of the capture text is unknown; this crate reads version 1")]
    Version { version: String },
    #[error("{at}: no family `{name}` in `families`")]
    UnknownFamily { at: Place, name: String },
    #[error("{at}: family `{family}` has no operation `{name}` in this direction")]
    UnknownOperation {
        at: Place,
        family: String,
        name: String,
    },
    #[error("{at}: attribute set `{set}` has no attribute `{name}`")]
    UnknownAttribute {
        at: Place,
        set: String,
        name: String,
    },
    #[error("{at}: definition `{definition}` has no entry `{name}`")]
    UnknownEntry {
        at: Place,
        definition: String,
        name: String,
    },
    #[error("{at}: no flag `{name}`")]
    UnknownFlag { at: Place, name: String },
    #[error("{at}: no spec of family `{family}` gives the name `{name}`")]
    NoSpec {
        at: Place,
        family: String,
        name: String,
    },
    #[error("{at}: the spec gives attribute `{name}` a kind that has no text form")]
    NoTextForm { at: Place, name: String },
    #[error("{at}: {value} is out of range for {kind}")]
    OutOfRange {
        at: Place,
        value: i128,
        kind: &'static str,
    },
    #[error("{at}: expected {expected}")]
    Shape { at: Place, expected: &'static str },
    #[error("{at}: no key `{key}`")]
    Missing { at: Place, key: String },
    #[error("{at}: unknown key {key}")]
    Unexpected { at: Place, key: String },
    #[error("{at}: `{text}` is not bytes in hex")]
    Hex { at: Place, text: String },
    #[error("{at}: {len} bytes do not fit in {limit} bytes")]
    TooLong { at: Place, len: usize, limit: usize },
    #[error("{at}: the value has {len} bytes; its fixed length is {fixed} bytes")]
    WrongLength { at: Place, len: usize, fixed: usize },
    #[error("{at}: a zero byte at {position} inside the string")]
    Nul { at: Place, position: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Document,
    Entry { entry: usize },
    Message { entry: usize, message: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub part: Part,
    pub name: String,
}

// slopguard-disable-next-line no-manual-display -- each part formats its numbers into the text
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.part {
            Part::Document => write!(f, "`{}`", self.name),
            Part::Entry { entry } => write!(f, "entry {entry}, `{}`", self.name),
            Part::Message { entry, message } => {
                write!(f, "entry {entry}, message {message}, `{}`", self.name)
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Path<'a> {
    Root,
    Key(&'a Path<'a>, &'a str),
}

impl Path<'_> {
    fn name(&self) -> String {
        match self {
            Self::Root => String::new(),
            Self::Key(Self::Root, x) => (*x).to_owned(),
            Self::Key(up, x) => format!("{}.{x}", up.name()),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct At<'a> {
    part: Part,
    path: Path<'a>,
}

impl<'a> At<'a> {
    pub(crate) const fn new(part: Part) -> Self {
        Self {
            part,
            path: Path::Root,
        }
    }

    pub(crate) const fn key<'b>(&'b self, name: &'b str) -> At<'b>
    where
        'a: 'b,
    {
        At {
            part: self.part,
            path: Path::Key(&self.path, name),
        }
    }

    pub(crate) fn place(&self) -> Place {
        Place {
            part: self.part,
            name: self.path.name(),
        }
    }

    pub(crate) fn shape(&self, expected: &'static str) -> Error {
        Error::Shape {
            at: self.place(),
            expected,
        }
    }

    pub(crate) fn too_long(&self, len: usize, limit: usize) -> Error {
        Error::TooLong {
            at: self.place(),
            len,
            limit,
        }
    }
}
