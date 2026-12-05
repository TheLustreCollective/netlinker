#![doc = include_str!("../README.md")]

mod builder;
mod error;
mod family;
mod kernel;
mod plain;
mod policy;
mod source;
mod text;
mod uapi;

pub use crate::{
    builder::{Builder, Difference, Output, compare, configure},
    error::Error,
    source::Source,
};
