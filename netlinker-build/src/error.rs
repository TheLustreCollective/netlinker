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
    #[error("{place}: no do, dump, notify or event to number it by")]
    Unnumbered { place: String },
}
