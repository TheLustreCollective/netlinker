use crate::{Error, Source, family::Family, kernel, policy, runtime, text::Include, uapi, user};
use std::{borrow::Cow, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Uapi,
    Policy,
    Family,
    User,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub line: usize,
    pub committed: Option<String>,
    pub generated: Option<String>,
}

impl core::fmt::Display for Difference {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let side = |x: &Option<String>| match x {
            Some(x) => format!("{x:?}"),
            None => "the end of the file".to_owned(),
        };

        write!(
            f,
            "line {}: the committed file has {}, the generator gives {}",
            self.line,
            side(&self.committed),
            side(&self.generated)
        )
    }
}

pub fn compare(committed: &str, generated: &str) -> Option<Difference> {
    let (mut a, mut b) = (committed.split('\n'), generated.split('\n'));

    (1..)
        .map(|line| (line, a.next(), b.next()))
        .find(|(_, a, b)| a != b || a.is_none())
        .and_then(|(line, a, b)| match (a, b) {
            (None, None) => None,
            (a, b) => Some(Difference {
                line,
                committed: a.map(str::to_owned),
                generated: b.map(str::to_owned),
            }),
        })
}

#[derive(Clone, Debug)]
pub struct Builder {
    kernel_doc: bool,
    licence: Option<String>,
    kernel: kernel::Settings,
    runtime_header: Cow<'static, str>,
    sized_reads: Vec<String>,
}

pub const fn configure() -> Builder {
    Builder {
        kernel_doc: false,
        licence: None,
        kernel: kernel::Settings::new(),
        runtime_header: Cow::Borrowed("netlinker.h"),
        sized_reads: vec![],
    }
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    move |e| Error::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}

impl Builder {
    #[must_use]
    pub const fn kernel_doc(mut self, x: bool) -> Self {
        self.kernel_doc = x;

        self
    }

    #[must_use]
    pub fn licence(mut self, spdx: impl Into<String>) -> Self {
        self.licence = Some(spdx.into());

        self
    }

    #[must_use]
    pub fn validate_guard(mut self, name: impl Into<String>) -> Self {
        self.kernel.validate_guard = Some(name.into());

        self
    }

    #[must_use]
    pub fn resv_start_op_guard(mut self, name: impl Into<String>) -> Self {
        self.kernel.resv_start_op_guard = Some(name.into());

        self
    }

    #[must_use]
    pub const fn parallel_ops(mut self, x: bool) -> Self {
        self.kernel.parallel_ops = x;

        self
    }

    #[must_use]
    pub const fn netnsok(mut self, x: bool) -> Self {
        self.kernel.netnsok = x;

        self
    }

    #[must_use]
    pub fn kernel_include_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.kernel.include_prefix = Some(prefix.into());

        self
    }

    #[must_use]
    pub fn runtime_header(mut self, path: impl Into<String>) -> Self {
        self.runtime_header = Cow::Owned(path.into());

        self
    }

    #[must_use]
    pub fn sized_reads<S: Into<String>>(mut self, operations: impl IntoIterator<Item = S>) -> Self {
        self.sized_reads = operations.into_iter().map(Into::into).collect();

        self
    }

    pub fn generate(&self, source: &Source, x: Output) -> Result<String, Error> {
        let family = Family::new(source, self.licence.as_deref())?;

        match x {
            Output::Uapi => uapi::render(&family, self.kernel_doc),
            Output::Policy => policy::render(&family, &self.kernel.uapi(&family)?),
            Output::Family => kernel::render(&family, &self.kernel),
            Output::User => user::render(
                &family,
                &Include::setting("runtime_header", self.runtime_header.to_string())?,
                &self.sized_reads,
            ),
        }
    }

    pub fn write(&self, source: &Source, x: Output, path: impl AsRef<Path>) -> Result<(), Error> {
        save(path.as_ref(), &self.generate(source, x)?)
    }

    pub fn check(
        &self,
        source: &Source,
        x: Output,
        path: impl AsRef<Path>,
    ) -> Result<Option<Difference>, Error> {
        against(path.as_ref(), &self.generate(source, x)?)
    }

    pub fn runtime(&self) -> Result<String, Error> {
        runtime::render(self.licence.as_deref())
    }

    pub fn write_runtime(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        save(path.as_ref(), &self.runtime()?)
    }

    pub fn check_runtime(&self, path: impl AsRef<Path>) -> Result<Option<Difference>, Error> {
        against(path.as_ref(), &self.runtime()?)
    }
}

fn save(path: &Path, text: &str) -> Result<(), Error> {
    std::fs::write(path, text).map_err(io(path))
}

fn against(path: &Path, generated: &str) -> Result<Option<Difference>, Error> {
    let committed = std::fs::read_to_string(path).map_err(io(path))?;

    Ok(compare(&committed, generated))
}
