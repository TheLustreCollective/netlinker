#![doc = include_str!("../README.md")]

mod builder;
mod error;
mod generate;
pub mod resolve;
pub mod spec;

pub use crate::{
    builder::{Builder, Unknown, Visibility, configure},
    error::Error,
};
