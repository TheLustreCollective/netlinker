use crate::Error;
use netlinker_build::spec::Spec;
use std::path::Path;

const SPDX: &str = "# SPDX-License-Identifier:";

#[derive(Debug)]
pub struct Source {
    pub(crate) path: String,
    pub(crate) license: Option<String>,
    pub(crate) spec: Spec,
}

impl Source {
    pub fn read(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();

        Self::named(path, path.display().to_string())
    }

    pub(crate) fn named(path: &Path, name: String) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path).map_err(|e| Error::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;

        Self::parse(name, &text)
    }

    pub fn parse(path: impl Into<String>, text: &str) -> Result<Self, Error> {
        let license = text
            .lines()
            .next()
            .and_then(|x| x.strip_prefix(SPDX))
            .map(|x| x.trim().to_owned());

        Ok(Self {
            path: path.into(),
            license,
            spec: text.parse()?,
        })
    }
}
