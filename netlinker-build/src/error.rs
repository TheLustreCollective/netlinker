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
    #[error("{place}: entry `{entry}` has no value and comes after the largest integer")]
    Overflow { place: String, entry: String },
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
    #[error("no out_dir and no OUT_DIR in the environment")]
    OutDir,
}
