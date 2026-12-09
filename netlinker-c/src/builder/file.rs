use crate::{
    Error,
    builder::{Difference, compare},
};
use std::path::Path;

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    move |e| Error::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    }
}

pub(crate) fn save(path: &Path, text: &str) -> Result<(), Error> {
    std::fs::write(path, text).map_err(io(path))
}

pub(crate) fn against(path: &Path, generated: &str) -> Result<Option<Difference>, Error> {
    let committed = std::fs::read_to_string(path).map_err(io(path))?;

    Ok(compare(&committed, generated))
}
