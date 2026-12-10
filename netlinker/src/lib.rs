#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod attrs;
#[cfg(any(feature = "record", feature = "replay"))]
mod capture;
mod client;
mod error;
mod family;
#[cfg(feature = "record")]
mod record;
#[cfg(feature = "replay")]
mod replay;
mod slot;
#[cfg(all(feature = "transport", target_os = "linux"))]
mod socket;
mod wire;
mod write;

#[cfg(feature = "record")]
pub use crate::record::Record;
#[cfg(feature = "replay")]
pub use crate::replay::{Replay, Sent};
#[cfg(all(feature = "transport", target_os = "linux"))]
pub use crate::socket::{Socket, SocketOptions};
pub use crate::{
    attrs::{Attr, Attrs},
    client::{Client, OnInterrupt, RawReplies, RawReply, RawRequest, Replies, Transport},
    error::{Error, Fault, Place, convert},
    family::{Decode, Do, Dump, Encode, Family, Operation, OperationKind, Permission, Request},
    slot::{List, Slot},
    write::{Nest, put, put_sint, put_str, put_uint},
};
#[cfg(all(feature = "transport", not(target_os = "linux")))]
use tokio as _;

#[macro_export]
macro_rules! include_family {
    ($name:literal) => {
        include!(concat!(env!("OUT_DIR"), "/", $name, ".rs"));
    };
}
