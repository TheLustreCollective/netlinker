pub mod counts;
#[cfg(feature = "capture")]
pub mod replay;

use netlinker::{Decode, Encode, Error};
use netlinker_fixtures::{
    device, encoded,
    strict::{Get, Mode, SetRequest, Stat},
};
use std::hint::black_box;

pub fn stat() -> Vec<u8> {
    encoded(&Stat {
        id: 1,
        mode: Mode::Busy,
        counter: 2,
    })
}

pub fn get() -> Vec<u8> {
    encoded(&device())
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
