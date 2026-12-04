pub mod strict {
    include!("../../netlinker/tests/fixtures/gadget.rs");
}

#[path = "../../netlinker/tests/support/gadget.rs"]
mod support;

use netlinker::{Decode, Encode, Error};
use std::hint::black_box;
use strict::{Get, Link, Mode, SetRequest, Stat};

pub fn stat() -> Vec<u8> {
    support::stat(&Stat {
        id: 1,
        mode: Mode::Busy,
        counter: 2,
    })
    .concat()
}

pub fn device() -> Get<'static> {
    Get {
        id: 7,
        name: "eth0",
        mode: Mode::Busy,
        online: true,
        port: 443,
        counter: 1 << 40,
        offset: -3,
        size: 1 << 33,
        delta: -9,
        level: 200,
        tilt: -1,
        skew: -300,
        drift: i64::MIN,
        caps: 3,
        hash: &[0xde, 0xad],
        addr: vec![1, 2],
        alias: vec!["a", "b"],
        link: Link {
            peer: "up",
            speed: 10,
        },
        history: vec![Link {
            peer: "old",
            speed: 1,
        }],
    }
}

pub fn get() -> Vec<u8> {
    support::get(&device()).concat()
}

pub fn set() -> SetRequest<'static> {
    SetRequest::from(&device())
}

pub mod routine {
    use super::{Decode, Encode, Error, Get, SetRequest, Stat, black_box};

    #[hotpath::measure]
    pub fn decode_stat(x: &[u8]) -> Result<Stat, Error> {
        Stat::decode(black_box(x))
    }

    #[hotpath::measure]
    pub fn decode_get(x: &[u8]) -> Result<Get<'_>, Error> {
        Get::decode(black_box(x))
    }

    #[hotpath::measure]
    pub fn encode_set((x, mut buf): (&SetRequest<'_>, Vec<u8>)) -> Result<Vec<u8>, Error> {
        black_box(x).encode(&mut buf)?;

        Ok(buf)
    }
}
