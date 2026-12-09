//! Shared parts of the fuzz targets: the families that the build script
//! generates, a transport that plays datagrams from the input, a bound on the
//! largest allocation, the canonical text of a record, the text of an error,
//! and the C glue.

mod alloc;
pub mod c;
pub mod canon;
pub mod reply;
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

#[cfg(test)]
mod tests {
    use super::told;

    #[test]
    fn told_gives_the_value() {
        assert_eq!(told(Ok::<u8, &str>(7)), Some(7));
    }

    #[test]
    fn told_gives_none_for_an_error_with_text() {
        assert_eq!(told(Err::<u8, _>("bad")), None);
    }

    #[test]
    #[should_panic(expected = "an error with no text")]
    fn told_panics_on_an_error_with_no_text() {
        told(Err::<u8, _>(""));
    }
}
