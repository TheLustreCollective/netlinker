use crate::{Attrs, Decode, Do, Dump, Encode, Error, Family, Request, Slot, put, put_str};

pub(crate) enum Toy {}

impl Family for Toy {
    const NAME: &'static str = "toy";
    const VERSION: u8 = 1;
}

pub(crate) enum Drum {}

impl Family for Drum {
    const NAME: &'static str = "drum";
    const VERSION: u8 = 3;
}

pub(crate) struct Ping;

impl Encode for Ping {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error> {
        put(buf, 1, &[7]).map_err(|e| e.at("ping", "id"))
    }
}

impl Request for Ping {
    type Family = Toy;
    type Reply<'a> = ();

    const COMMAND: u8 = 1;
}

impl Do for Ping {}

pub(crate) struct Get;

impl Encode for Get {
    fn encode(&self, _: &mut Vec<u8>) -> Result<(), Error> {
        Ok(())
    }
}

impl Request for Get {
    type Family = Toy;
    type Reply<'a> = Name<'a>;

    const COMMAND: u8 = 2;
}

impl Do for Get {}

impl Dump for Get {}

pub(crate) struct Beat;

impl Encode for Beat {
    fn encode(&self, _: &mut Vec<u8>) -> Result<(), Error> {
        Ok(())
    }
}

impl Request for Beat {
    type Family = Drum;
    type Reply<'a> = ();

    const COMMAND: u8 = 4;
}

impl Do for Beat {}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Name<'a>(pub(crate) &'a str);

impl<'a> Decode<'a> for Name<'a> {
    fn decode(payload: &'a [u8]) -> Result<Self, Error> {
        let mut x = Slot::new("name", "name");

        for attr in Attrs::new("name", payload) {
            x.put(attr?.str())?;
        }

        x.required().map(Name)
    }
}

impl Encode for Name<'_> {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error> {
        put_str(buf, 1, self.0).map_err(|e| e.at("name", "name"))
    }
}
