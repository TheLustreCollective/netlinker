#![doc = include_str!("../README.md")]

mod builder;
mod error;
mod family;
mod kernel;
mod nest;
mod place;
mod plain;
mod policy;
mod print;
mod read;
mod reply;
mod runtime;
mod settings;
mod source;
mod text;
mod uapi;
mod user;

pub use crate::{
    builder::{Builder, Difference, Output, compare, configure},
    error::Error,
    family::Mode,
    settings::{Configured, configure_with, from_settings},
    source::Source,
};
