use crate::Error;
use netlinker_build::spec::Spec;
use std::path::Path;

const SPDX: &str = "# SPDX-License-Identifier:";

#[derive(Debug)]
pub struct Source {
    pub(crate) path: String,
    pub(crate) licence: Option<String>,
    pub(crate) spec: Spec,
}

impl Source {
    pub fn read(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();

        let text = std::fs::read_to_string(path).map_err(|e| Error::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;

        Self::parse(path.display().to_string(), &text)
    }

    pub fn parse(path: impl Into<String>, text: &str) -> Result<Self, Error> {
        let licence = text
            .lines()
            .next()
            .and_then(|x| x.strip_prefix(SPDX))
            .map(|x| x.trim().to_owned());

        Ok(Self {
            path: path.into(),
            licence,
            spec: text.parse()?,
        })
    }
}
