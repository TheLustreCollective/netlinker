use crate::{Attrs, Error};

pub trait Family {
    const NAME: &'static str;
    const VERSION: u8;

    /// The commands of the event operations of the family. A dump skips a
    /// message with one of these commands.
    const EVENTS: &'static [u8] = &[];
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

impl Decode<'_> for () {
    fn decode(payload: &[u8]) -> Result<Self, Error> {
        match Attrs::new("no reply", payload).next() {
            None => Ok(()),
            Some(Err(e)) => Err(e),
            Some(Ok(x)) => Err(Error::Unknown {
                set: "no reply",
                kind: x.kind(),
            }),
        }
    }
}
