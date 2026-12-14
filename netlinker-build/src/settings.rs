use crate::{Builder, Error, Unknown, Visibility, configure, spec::Extension};
use ordermap::OrderMap;
use serde::Deserialize;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

/// One file for each spec, so that the Rust and the C generator of a family
/// cannot disagree about which field is optional.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct File {
    pub spec: PathBuf,
    #[serde(default)]
    pub records: Records,
    #[serde(default)]
    rust: Rust,
    #[serde(default)]
    pub c: C,
    #[serde(skip)]
    dir: PathBuf,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Records {
    pub optional: Vec<String>,
    pub optional_request: Vec<String>,
    pub optional_reply: Vec<String>,
    pub one_of: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
struct Rust {
    operations: Option<Vec<String>>,
    build_client: Option<bool>,
    build_server: Option<bool>,
    unknown_attributes: Option<Unknown>,
    visibility: Option<Visibility>,
    rename: OrderMap<String, String>,
    field_type: OrderMap<String, String>,
    type_attribute: OrderMap<String, String>,
    field_attribute: OrderMap<String, String>,
    extern_path: OrderMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct C {
    pub license: Option<String>,
    pub validate_guard: Option<String>,
    pub resv_start_op_guard: Option<String>,
    pub split_ops: bool,
    pub split_ops_guard: Option<String>,
    pub parallel_ops: bool,
    pub netnsok: bool,
    pub policy_header: Option<String>,
    pub reply_header: Option<String>,
    pub runtime_header: Option<String>,
    pub sized_reads: Vec<String>,
    pub kernel_include_prefix: Option<String>,
    pub kernel_doc: bool,
    pub push: Vec<String>,
    pub push_values: Vec<String>,
    pub partial: Vec<String>,
    pub outputs: Outputs,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Outputs {
    pub uapi: Option<PathBuf>,
    pub policy: Option<PathBuf>,
    pub family: Option<PathBuf>,
    pub reply: Option<PathBuf>,
    pub user: Option<PathBuf>,
    pub runtime: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Configured {
    file: PathBuf,
    spec: PathBuf,
    builder: Builder,
}

pub fn from_settings(file: impl AsRef<Path>) -> Result<Configured, Error> {
    let file = file.as_ref();
    let x = File::read(file)?;

    Ok(Configured {
        file: file.to_owned(),
        builder: x.builder(),
        spec: x.spec_file(),
    })
}

fn within(file: &Path, e: Error) -> Error {
    Error::Settings {
        file: file.display().to_string(),
        source: Box::new(e),
    }
}

type Record = fn(Builder, &String) -> Builder;

type Rule = fn(Builder, &String, &String) -> Builder;

impl File {
    pub fn read(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();

        let text = std::fs::read_to_string(path).map_err(|e| Error::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;

        let x: Self = serde_saphyr::from_str(&text).map_err(|e| {
            within(
                path,
                Error::Parse {
                    message: e.to_string(),
                },
            )
        })?;

        Ok(Self {
            dir: path.parent().unwrap_or(Path::new("")).to_owned(),
            ..x
        })
    }

    #[must_use]
    pub fn spec_file(&self) -> PathBuf {
        self.dir.join(&self.spec)
    }

    fn builder(&self) -> Builder {
        let records: &[(&Vec<String>, Record)] = &[
            (&self.records.optional, |b, x| b.optional(x)),
            (&self.records.optional_request, |b, x| b.optional_request(x)),
            (&self.records.optional_reply, |b, x| b.optional_reply(x)),
            (&self.records.one_of, |b, x| b.one_of(x)),
        ];

        let rules: &[(&OrderMap<String, String>, Rule)] = &[
            (&self.rust.rename, |b, path, x| b.rename(path, x)),
            (&self.rust.field_type, |b, path, x| b.field_type(path, x)),
            (&self.rust.type_attribute, |b, path, x| {
                b.type_attribute(path, x)
            }),
            (&self.rust.field_attribute, |b, path, x| {
                b.field_attribute(path, x)
            }),
            (&self.rust.extern_path, |b, path, x| b.extern_path(path, x)),
        ];

        let builder = records
            .iter()
            .flat_map(|&(xs, set)| xs.iter().map(move |x| (x, set)))
            .fold(configure(), |b, (x, set)| set(b, x));

        let builder = rules
            .iter()
            .flat_map(|&(xs, set)| xs.iter().map(move |(path, x)| (path, x, set)))
            .fold(builder, |b, (path, x, set)| set(b, path, x));

        let builder = self
            .rust
            .operations
            .iter()
            .fold(builder, |b, x| b.operations(x));

        let builder = self
            .rust
            .build_client
            .into_iter()
            .fold(builder, Builder::build_client);

        let builder = self
            .rust
            .build_server
            .into_iter()
            .fold(builder, Builder::build_server);

        let builder = self
            .rust
            .unknown_attributes
            .into_iter()
            .fold(builder, Builder::unknown_attributes);

        self.rust
            .visibility
            .into_iter()
            .fold(builder, Builder::visibility)
    }
}

impl Configured {
    #[must_use]
    pub fn out_dir(mut self, x: impl Into<PathBuf>) -> Self {
        self.builder = self.builder.out_dir(x);

        self
    }

    pub fn compile<X: Extension>(&self) -> Result<PathBuf, Error> {
        let out = self
            .builder
            .compile::<X>(&self.spec)
            .map_err(|e| within(&self.file, e))?;

        writeln!(
            std::io::stdout(),
            "cargo::rerun-if-changed={}",
            self.file.display()
        )
        .map_err(|e| Error::Io {
            path: "stdout".to_owned(),
            message: e.to_string(),
        })?;

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::{Records, Rust};
    use netlinker_fixtures::{keys, setters};
    use std::collections::BTreeSet;

    #[test]
    fn each_setter_of_the_builder_but_out_dir_has_a_key() {
        let expected: BTreeSet<String> = setters(include_str!("builder.rs"))
            .into_iter()
            .filter(|x| x != "out-dir")
            .collect();

        let found: BTreeSet<String> = keys::<Rust>()
            .into_iter()
            .chain(keys::<Records>())
            .flatten()
            .collect();

        assert_eq!(found, expected);
    }
}
