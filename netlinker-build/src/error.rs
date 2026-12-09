#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{message}")]
    Parse { message: String },
    #[error("{place}: no {kind} `{name}`")]
    Reference {
        place: String,
        kind: &'static str,
        name: String,
    },
    #[error("{place}: {item} `{name}` has no value and comes after the largest value, {limit}")]
    Overflow {
        place: String,
        item: &'static str,
        name: String,
        limit: i64,
    },
    #[error("{place}: {item} `{name}` has the value {value}, above the largest value, {limit}")]
    TooLarge {
        place: String,
        item: &'static str,
        name: String,
        value: u16,
        limit: u16,
    },
    #[error("{place}: the number 0 is only for an unused or pad attribute")]
    Reserved { place: String },
    #[error("{place}: attribute `{name}` has the value {value}, but its base gives it {base}")]
    Renumbered {
        place: String,
        name: String,
        value: u16,
        base: u16,
    },
    #[error("{place}: attributes `{first}` and `{second}` have the same number, {value}")]
    SameNumber {
        place: String,
        first: String,
        second: String,
        value: u16,
    },
    #[error("{place}: {kind} `{name}` occurs more than once")]
    Repeated {
        place: String,
        kind: &'static str,
        name: String,
    },
    #[error("{place}: no do, dump, notify or event to number it by")]
    Unnumbered { place: String },
    #[error("{place}: {construct} is not supported")]
    Unsupported {
        construct: &'static str,
        place: String,
    },
    #[error("`{name}` cannot be a Rust identifier")]
    Ident { name: String },
    #[error("`{name}` names two different things in the output")]
    Collision { name: String },
    #[error("generated code does not parse: {message}")]
    Syntax { message: String },
    #[error("setting `{path}`: {problem}")]
    Setting { path: String, problem: &'static str },
    #[error("{path}: {message}")]
    Io { path: String, message: String },
    #[error("{file}: {source}")]
    Settings {
        file: String,
        #[source]
        source: Box<Error>,
    },
    #[error("no out_dir and no OUT_DIR in the environment")]
    OutDir,
}
