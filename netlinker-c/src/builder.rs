use crate::{
    Error, Source,
    family::Family,
    kernel, policy,
    reply::{self, Setting, Sides},
    runtime,
    text::Include,
    uapi, user,
};
use std::{borrow::Cow, path::Path};

mod file;

pub(crate) use file::{against, save};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Uapi,
    Policy,
    Family,
    Reply,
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
    license: Option<String>,
    kernel: kernel::Settings,
    runtime_header: Cow<'static, str>,
    sized_reads: Vec<String>,
    settings: Vec<(String, Setting)>,
}

pub const fn configure() -> Builder {
    Builder {
        kernel_doc: false,
        license: None,
        kernel: kernel::Settings::new(),
        runtime_header: Cow::Borrowed("netlinker.h"),
        sized_reads: vec![],
        settings: vec![],
    }
}

impl Builder {
    #[must_use]
    pub const fn kernel_doc(mut self, x: bool) -> Self {
        self.kernel_doc = x;

        self
    }

    #[must_use]
    pub fn license(mut self, spdx: impl Into<String>) -> Self {
        self.license = Some(spdx.into());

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
    pub fn split_ops(mut self, x: bool) -> Self {
        self.kernel.split = match x {
            true => kernel::Split::On,
            false => kernel::Split::Off,
        };

        self
    }

    #[must_use]
    pub fn split_ops_guard(mut self, name: impl Into<String>) -> Self {
        self.kernel.split = kernel::Split::Guarded(name.into());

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

    #[must_use]
    pub fn policy_header(mut self, path: impl Into<String>) -> Self {
        self.kernel.policy_header = Some(path.into());

        self
    }

    #[must_use]
    pub fn reply_header(mut self, path: impl Into<String>) -> Self {
        self.kernel.reply_header = Some(path.into());

        self
    }

    fn setting(mut self, path: impl Into<String>, x: Setting) -> Self {
        self.settings.push((path.into(), x));

        self
    }

    #[must_use]
    pub fn optional(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::Optional(Sides::Both))
    }

    #[must_use]
    pub fn optional_request(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::Optional(Sides::Request))
    }

    #[must_use]
    pub fn optional_reply(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::Optional(Sides::Reply))
    }

    #[must_use]
    pub fn one_of(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::OneOf)
    }

    #[must_use]
    pub fn push(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::Push)
    }

    #[must_use]
    pub fn push_values(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::PushValues)
    }

    #[must_use]
    pub fn partial(self, path: impl Into<String>) -> Self {
        self.setting(path, Setting::Partial)
    }

    pub fn generate(&self, source: &Source, x: Output) -> Result<String, Error> {
        let family = Family::new(source, self.license.as_deref())?;

        match x {
            Output::Uapi => uapi::render(&family, self.kernel_doc),
            Output::Policy => policy::render(&family, &self.kernel.uapi(&family)?),
            Output::Family => kernel::render(&family, &self.kernel, &self.settings),
            Output::Reply => reply::render(&family, &self.kernel.uapi(&family)?, &self.settings),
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
        runtime::render(self.license.as_deref())
    }

    pub fn write_runtime(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        save(path.as_ref(), &self.runtime()?)
    }

    pub fn check_runtime(&self, path: impl AsRef<Path>) -> Result<Option<Difference>, Error> {
        against(path.as_ref(), &self.runtime()?)
    }
}
