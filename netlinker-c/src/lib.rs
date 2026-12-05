#![doc = include_str!("../README.md")]

mod builder;
mod error;
mod family;
mod plain;
mod source;
mod uapi;

pub use crate::{
    builder::{Builder, Difference, Output, compare, configure},
    error::Error,
    source::Source,
};
