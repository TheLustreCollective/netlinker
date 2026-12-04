use crate::Error;

pub trait Family {
    const NAME: &'static str;
    const VERSION: u8;
}

pub trait Decode<'a>: Sized {
    fn decode(payload: &'a [u8]) -> Result<Self, Error>;
}

pub trait Encode {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error>;
}

pub trait Request: Encode {
    type Family: Family;
    type Reply<'a>: Decode<'a>;

    const COMMAND: u8;
}

pub trait Do: Request {}

pub trait Dump: Request {}
