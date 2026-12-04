use crate::{
    Error,
    generate::{Settings, generate},
    spec::{Extension, Spec},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unknown {
    #[default]
    Deny,
    Ignore,
}

#[derive(Clone, Debug, Default)]
pub struct Builder {
    operations: Option<Vec<String>>,
    unknown: Unknown,
}

pub fn configure() -> Builder {
    Builder::default()
}

impl Builder {
    #[must_use]
    pub fn operations<S: Into<String>>(mut self, xs: impl IntoIterator<Item = S>) -> Self {
        self.operations = Some(xs.into_iter().map(Into::into).collect());
        self
    }

    #[must_use]
    pub const fn unknown_attributes(mut self, x: Unknown) -> Self {
        self.unknown = x;
        self
    }

    pub fn generate<X: Extension>(&self, spec: &Spec<X>) -> Result<String, Error> {
        generate(
            spec,
            &Settings {
                operations: self.operations.as_deref(),
                unknown: self.unknown,
            },
        )
    }
}
