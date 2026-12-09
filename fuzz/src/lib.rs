//! Shared parts of the fuzz targets: the families that the build script
//! generates, a transport that plays datagrams from the input, a bound on the
//! largest allocation, the canonical text of a record, the text of an error,
//! and the C glue.

mod alloc;
pub mod c;
pub mod canon;
pub mod shadow;
mod wire;

pub use crate::{
    alloc::bounded,
    wire::{Script, block_on, walk},
};

/// The value, or `None` after a check that the error has a message.
pub fn told<T, E: core::fmt::Display>(x: Result<T, E>) -> Option<T> {
    x.inspect_err(|e| assert!(!e.to_string().is_empty(), "an error with no text"))
        .ok()
}

pub mod stock {
    include!(concat!(env!("OUT_DIR"), "/stock.rs"));
}

pub mod reader {
    include!(concat!(env!("OUT_DIR"), "/reader.rs"));
}
