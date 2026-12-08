use std::{fs, path::PathBuf};

/// The directory `name` below `root`, made if it does not exist. A test crate
/// gives `env!("CARGO_TARGET_TMPDIR")` as `root`: Cargo sets it only for the
/// test crate that it compiles.
pub fn scratch(root: &str, name: &str) -> PathBuf {
    let x = PathBuf::from(root).join(name);

    fs::create_dir_all(&x).expect("a scratch directory");

    x
}
