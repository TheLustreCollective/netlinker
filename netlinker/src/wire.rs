use crate::{Attrs, Decode, Encode, Error, Place, Slot, attrs::align, put_str};
use std::ops::Range;

pub(crate) const HEADER: usize = 16;
pub(crate) const GENL_HEADER: usize = 4;
const STATUS: usize = 4;

pub(crate) const ERROR: u16 = 2;
pub(crate) const DONE: u16 = 3;

pub(crate) const REQUEST: u16 = 0x1;
#[cfg(feature = "replay")]
pub(crate) const MULTI: u16 = 0x2;
pub(crate) const ACK: u16 = 0x4;
pub(crate) const DUMP_INTR: u16 = 0x10;
pub(crate) const DUMP: u16 = 0x300;
pub(crate) const CAPPED: u16 = 0x100;
pub(crate) const ACK_TLVS: u16 = 0x200;

const EXT_ACK: &str = "extended ack";
pub(crate) const EXT_ACK_MSG: u16 = 1;

pub(crate) const CTRL: u16 = 0x10;
pub(crate) const CTRL_VERSION: u8 = 2;
pub(crate) const CTRL_GET_FAMILY: u8 = 3;
pub(crate) const CTRL_FAMILY_ID: u16 = 1;
pub(crate) const CTRL_FAMILY_NAME: u16 = 2;
const CTRL_SET: &str = "nlctrl family";

#[must_use]
pub(crate) struct Open {
    start: usize,
}

impl Open {
    pub(crate) fn begin(buf: &mut Vec<u8>, kind: u16, flags: u16, seq: u32) -> Self {
        let start = buf.len();

        buf.extend_from_slice(&[0; 4]);
        buf.extend_from_slice(&kind.to_ne_bytes());
        buf.extend_from_slice(&flags.to_ne_bytes());
        buf.extend_from_slice(&seq.to_ne_bytes());
        buf.extend_from_slice(&[0; 4]);

        Self { start }
    }

    pub(crate) fn end(self, buf: &mut Vec<u8>) -> Result<(), Error> {
        let len = buf.len() - self.start;
        let x = u32::try_from(len).map_err(|_| Error::Oversize { len })?;

        for (to, from) in buf.iter_mut().skip(self.start).zip(x.to_ne_bytes()) {
            *to = from;
        }

        buf.resize(align(buf.len()), 0);

        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Command {
    pub(crate) family: u16,
    pub(crate) command: u8,
    pub(crate) version: u8,
    pub(crate) flags: u16,
}

pub(crate) fn request(
    buf: &mut Vec<u8>,
    x: Command,
    seq: u32,
    payload: &impl Encode,
) -> Result<(), Error> {
    buf.clear();

    let message = Open::begin(buf, x.family, x.flags, seq);

    buf.extend_from_slice(&[x.command, x.version, 0, 0]);

    payload.encode(buf)?;

    message.end(buf)
}

pub(crate) struct Frame<'a> {
    pub(crate) kind: u16,
    pub(crate) flags: u16,
    pub(crate) seq: u32,
    pub(crate) body: &'a [u8],
    start: usize,
    pub(crate) next: usize,
}

pub(crate) fn frame(datagram: &[u8], at: usize) -> Option<Result<Frame<'_>, Error>> {
    let rest = datagram.get(at..).filter(|x| !x.is_empty())?;

    Some(parse(rest).map(|(x, body)| Frame {
        kind: x.kind,
        flags: x.flags,
        seq: x.seq,
        body,
        start: at + HEADER,
        next: at + align(x.len),
    }))
}

struct Header {
    len: usize,
    kind: u16,
    flags: u16,
    seq: u32,
}

fn header(xs: &[u8]) -> Option<Header> {
    let ([l0, l1, l2, l3, t0, t1, f0, f1, s0, s1, s2, s3, ..], _) =
        xs.split_first_chunk::<HEADER>()?;

    Some(Header {
        len: usize::try_from(u32::from_ne_bytes([*l0, *l1, *l2, *l3])).unwrap_or(usize::MAX),
        kind: u16::from_ne_bytes([*t0, *t1]),
        flags: u16::from_ne_bytes([*f0, *f1]),
        seq: u32::from_ne_bytes([*s0, *s1, *s2, *s3]),
    })
}

fn parse(rest: &[u8]) -> Result<(Header, &[u8]), Error> {
    let truncated = |need, have| Error::Truncated {
        set: "netlink message",
        need,
        have,
    };

    let x = header(rest).ok_or(truncated(HEADER, rest.len()))?;

    if x.len < HEADER {
        return Err(truncated(HEADER, x.len));
    }

    let body = rest
        .get(HEADER..x.len)
        .ok_or(truncated(x.len, rest.len()))?;

    Ok((x, body))
}

pub(crate) struct Message {
    pub(crate) command: u8,
    pub(crate) version: u8,
    pub(crate) attributes: Range<usize>,
}

pub(crate) enum Part {
    Record(Message),
    Event,
}

impl Frame<'_> {
    pub(crate) fn part(&self, events: &[u8]) -> Result<Part, Error> {
        let x = self.message()?;

        Ok(match events.contains(&x.command) {
            true => Part::Event,
            false => Part::Record(x),
        })
    }

    pub(crate) fn message(&self) -> Result<Message, Error> {
        let ([command, version, ..], _) =
            self.body
                .split_first_chunk::<GENL_HEADER>()
                .ok_or(Error::Truncated {
                    set: "generic netlink message",
                    need: GENL_HEADER,
                    have: self.body.len(),
                })?;

        Ok(Message {
            command: *command,
            version: *version,
            attributes: self.start + GENL_HEADER..self.start + self.body.len(),
        })
    }

    pub(crate) fn status(&self) -> Result<(), Error> {
        let (status, _) = self
            .body
            .split_first_chunk::<STATUS>()
            .ok_or(self.short(STATUS))?;

        let errno = match i32::from_ne_bytes(*status) {
            0 => return Ok(()),
            x => x.saturating_abs(),
        };

        let message = match self.flags & ACK_TLVS {
            0 => None,
            _ => text(self.extended_ack()?)?,
        };

        let place = match self.kind {
            DONE => Place::DumpEnd,
            _ => Place::ErrorMessage,
        };

        Err(Error::Kernel {
            errno,
            message,
            place,
        })
    }

    fn extended_ack(&self) -> Result<&[u8], Error> {
        let start = match (self.kind, self.flags & CAPPED) {
            (DONE, _) => STATUS,
            (_, 0) => STATUS + align(self.request_len()?),
            _ => STATUS + HEADER,
        };

        self.body.get(start..).ok_or(self.short(start))
    }

    fn request_len(&self) -> Result<usize, Error> {
        let request = self.body.get(STATUS..).unwrap_or_default();

        let len = header(request).ok_or(self.short(STATUS + HEADER))?.len;

        request
            .get(..len)
            .map(<[u8]>::len)
            .ok_or(self.short(STATUS.saturating_add(len)))
    }

    const fn short(&self, need: usize) -> Error {
        Error::Truncated {
            set: "kernel status",
            need,
            have: self.body.len(),
        }
    }
}

fn text(xs: &[u8]) -> Result<Option<String>, Error> {
    for x in Attrs::new(EXT_ACK, xs) {
        let x = x?;

        if x.kind() == EXT_ACK_MSG {
            return x
                .str()
                .map(|x| Some(x.to_owned()))
                .map_err(|e| e.at(EXT_ACK, "msg"));
        }
    }

    Ok(None)
}

pub(crate) struct Lookup(pub(crate) &'static str);

impl Encode for Lookup {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error> {
        put_str(buf, CTRL_FAMILY_NAME, self.0).map_err(|e| e.at(CTRL_SET, "name"))
    }
}

pub(crate) struct FamilyId(pub(crate) u16);

impl Decode<'_> for FamilyId {
    fn decode(payload: &[u8]) -> Result<Self, Error> {
        let mut id = Slot::new(CTRL_SET, "id");

        for x in Attrs::new(CTRL_SET, payload) {
            let x = x?;

            if x.kind() == CTRL_FAMILY_ID {
                id.put(x.u16())?;
            }
        }

        id.required().map(Self)
    }
}
