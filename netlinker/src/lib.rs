#![doc = include_str!("../README.md")]

mod attrs;
mod client;
mod error;
mod family;
mod slot;
mod wire;
mod write;

pub use crate::{
    attrs::{Attr, Attrs},
    client::{Client, Replies, Transport},
    error::{Error, Fault, convert},
    family::{Decode, Do, Dump, Encode, Family, Request},
    slot::{List, Slot},
    write::{Nest, put, put_sint, put_str, put_uint},
};

#[macro_export]
macro_rules! include_family {
    ($name:literal) => {
        include!(concat!(env!("OUT_DIR"), "/", $name, ".rs"));
    };
}
