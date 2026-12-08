use crate::{
    Error,
    generate::{Setting, Settings, Side, Sides, generate},
    spec::{Extension, Spec},
};
use serde::Deserialize;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unknown {
    Deny,
    Ignore,
}

/// Who can name the generated items: the family marker, the records, the
/// requests, the enums, the client, and their fields and methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
    /// `pub`, for a module that is part of the public API of your crate.
    Public,
    /// `pub(crate)`, for a private module, so that the output passes the
    /// `unreachable_pub` lint and stays out of the public API of your crate.
    Crate,
}

#[derive(Clone, Debug)]
pub struct Builder {
    operations: Option<Vec<String>>,
    client: bool,
    server: bool,
    unknown: Unknown,
    visibility: Visibility,
    rules: Vec<(String, Setting)>,
    out_dir: Option<PathBuf>,
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    move |e| Error::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}

pub fn configure() -> Builder {
    Builder {
        operations: None,
        client: true,
        server: false,
        unknown: Unknown::Deny,
        visibility: Visibility::Public,
        rules: vec![],
        out_dir: None,
    }
}

impl Builder {
    #[must_use]
    pub fn operations<S: Into<String>>(mut self, xs: impl IntoIterator<Item = S>) -> Self {
        self.operations = Some(xs.into_iter().map(Into::into).collect());

        self
    }

    #[must_use]
    /// Generates the client of the family, with one async method for each operation
    /// and mode (default: `true`).
    pub const fn build_client(mut self, x: bool) -> Self {
        self.client = x;

        self
    }

    #[must_use]
    /// Generates `Encode` for the reply records, so a test can script replies
    /// (default: `false`).
    pub const fn build_server(mut self, x: bool) -> Self {
        self.server = x;

        self
    }

    /// Sets what a decoder does with an attribute that the spec does not name
    /// (default: [`Unknown::Deny`]).
    #[must_use]
    pub const fn unknown_attributes(mut self, x: Unknown) -> Self {
        self.unknown = x;

        self
    }

    /// Sets the visibility of the generated items (default:
    /// [`Visibility::Public`]). Use [`Visibility::Crate`] when the output goes
    /// into a private module.
    #[must_use]
    pub const fn visibility(mut self, x: Visibility) -> Self {
        self.visibility = x;

        self
    }

    fn rule(mut self, path: impl Into<String>, x: Setting) -> Self {
        self.rules.push((path.into(), x));

        self
    }

    #[must_use]
    pub fn rename(self, path: impl Into<String>, ident: impl Into<String>) -> Self {
        self.rule(path, Setting::Rename(ident.into()))
    }

    #[must_use]
    pub fn field_type(self, path: impl Into<String>, ty: impl Into<String>) -> Self {
        self.rule(path, Setting::FieldType(ty.into()))
    }

    /// Makes the field `Option<_>` in each request and each reply record that
    /// `path` matches: an absent attribute decodes as `None`, and a request
    /// writes the attribute only when it is `Some`.
    #[must_use]
    pub fn optional(self, path: impl Into<String>) -> Self {
        self.rule(path, Setting::Optional(Sides::Both))
    }

    /// As [`Builder::optional`], for the requests of one operation only
    /// (`<op>.<attribute>`): the reply records keep the field required.
    #[must_use]
    pub fn optional_request(self, path: impl Into<String>) -> Self {
        self.rule(path, Setting::Optional(Sides::One(Side::Request)))
    }

    /// As [`Builder::optional`], for the reply records of one operation only
    /// (`<op>.<attribute>`): the requests keep the field required.
    #[must_use]
    pub fn optional_reply(self, path: impl Into<String>) -> Self {
        self.rule(path, Setting::Optional(Sides::One(Side::Reply)))
    }

    #[must_use]
    pub fn one_of(self, path: impl Into<String>) -> Self {
        self.rule(path, Setting::OneOf)
    }

    #[must_use]
    pub fn type_attribute(self, path: impl Into<String>, attr: impl Into<String>) -> Self {
        self.rule(path, Setting::TypeAttribute(attr.into()))
    }

    #[must_use]
    pub fn field_attribute(self, path: impl Into<String>, attr: impl Into<String>) -> Self {
        self.rule(path, Setting::FieldAttribute(attr.into()))
    }

    #[must_use]
    pub fn extern_path(self, path: impl Into<String>, rust: impl Into<String>) -> Self {
        self.rule(path, Setting::ExternPath(rust.into()))
    }

    #[must_use]
    pub fn out_dir(mut self, x: impl Into<PathBuf>) -> Self {
        self.out_dir = Some(x.into());

        self
    }

    pub fn compile<X: Extension>(&self, spec: impl AsRef<Path>) -> Result<PathBuf, Error> {
        let spec = spec.as_ref();
        let text = std::fs::read_to_string(spec).map_err(io(spec))?;
        let parsed: Spec<X> = text.parse()?;

        let out = match &self.out_dir {
            Some(x) => x.clone(),
            None => std::env::var_os("OUT_DIR")
                .map(PathBuf::from)
                .ok_or(Error::OutDir)?,
        };

        let file = out.join(format!("{}.rs", parsed.name));

        std::fs::write(&file, self.generate(&parsed)?).map_err(io(&file))?;

        writeln!(
            std::io::stdout(),
            "cargo::rerun-if-changed={}",
            spec.display()
        )
        .map_err(io(Path::new("stdout")))?;

        Ok(file)
    }

    pub fn generate<X: Extension>(&self, spec: &Spec<X>) -> Result<String, Error> {
        generate(
            spec,
            &Settings {
                operations: self.operations.as_deref(),
                client: self.client,
                server: self.server,
                unknown: self.unknown,
                visibility: self.visibility,
                rules: &self.rules,
            },
        )
    }
}
