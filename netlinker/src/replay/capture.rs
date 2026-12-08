use crate::{
    Error,
    capture::{Direction, MAGIC, VERSION},
    wire::{HEADER, frame},
};
use std::{ops::Range, sync::Arc};

const HEAD: usize = MAGIC.len() + 1;
const ENTRY: usize = 5;
const SEQ: Range<usize> = 8..12;

#[derive(Default)]
pub(super) struct Capture {
    bytes: Arc<[u8]>,
    at: usize,
    seq: Option<(u32, u32)>,
}

struct Entry<'a> {
    direction: Direction,
    datagram: &'a [u8],
    next: usize,
}

fn head(bytes: &[u8]) -> Result<(), Error> {
    let [m0, m1, m2, m3, version] = bytes.first_chunk::<HEAD>().ok_or(Error::Truncated {
        set: "capture",
        need: HEAD,
        have: bytes.len(),
    })?;

    if [*m0, *m1, *m2, *m3] != MAGIC {
        return Err(Error::Magic);
    }

    if *version != VERSION {
        return Err(Error::CaptureVersion { version: *version });
    }

    Ok(())
}

fn entry(bytes: &[u8], at: usize) -> Option<Result<Entry<'_>, Error>> {
    let (byte, rest) = bytes.get(at..)?.split_first()?;

    let Ok(direction) = Direction::try_from(*byte) else {
        return Some(Err(Error::Direction { at, byte: *byte }));
    };

    let (len, rest) = rest.split_first_chunk::<4>()?;
    let len = usize::try_from(u32::from_be_bytes(*len)).ok()?;
    let datagram = rest.get(..len)?;

    Some(Ok(Entry {
        direction,
        datagram,
        next: at.saturating_add(ENTRY + len),
    }))
}

fn seq(datagram: &[u8]) -> Option<u32> {
    datagram
        .get(SEQ)
        .and_then(|x| x.try_into().ok())
        .map(u32::from_ne_bytes)
}

fn differs(recorded: &[u8], live: &[u8]) -> Option<usize> {
    recorded
        .iter()
        .zip(live)
        .zip(0..)
        .find(|&((a, b), at)| a != b && !SEQ.contains(&at))
        .map(|(_, at)| at)
        .or_else(|| (recorded.len() != live.len()).then(|| recorded.len().min(live.len())))
}

fn renumber(datagram: &mut [u8], from: u32, to: u32) {
    let mut at = 0;

    while let Some(Ok(x)) = frame(datagram, at) {
        let (seq, next) = (x.seq, x.next);

        if seq == from
            && let Some(x) = datagram.get_mut(at + SEQ.start..at + SEQ.end)
        {
            x.copy_from_slice(&to.to_ne_bytes());
        }

        at = next;
    }
}

fn check(bytes: &[u8]) -> Result<(), Error> {
    head(bytes)?;

    let mut at = HEAD;

    while let Some(x) = entry(bytes, at) {
        let x = x?;

        if x.direction == Direction::Sent {
            seq(x.datagram).ok_or(Error::Truncated {
                set: "recorded request",
                need: HEADER,
                have: x.datagram.len(),
            })?;
        }

        at = x.next;
    }

    Ok(())
}

fn next(bytes: &[u8], at: usize, direction: Direction) -> Option<Result<Entry<'_>, Error>> {
    entry(bytes, at).filter(|x| x.as_ref().map_or(true, |x| x.direction == direction))
}

impl Capture {
    pub(super) fn new(bytes: Arc<[u8]>) -> Result<Self, Error> {
        check(&bytes)?;

        Ok(Self {
            bytes,
            at: HEAD,
            seq: None,
        })
    }

    pub(super) fn send(&mut self, live: &[u8]) -> Option<Result<(), Error>> {
        let Self { bytes, at, seq: to } = self;

        next(bytes, *at, Direction::Sent).map(|x| {
            let x = x?;

            if let Some(byte) = differs(x.datagram, live) {
                return Err(Error::Diverged {
                    at: byte,
                    recorded: x.datagram.to_vec(),
                    live: live.to_vec(),
                });
            }

            *to = seq(x.datagram).zip(seq(live));
            *at = x.next;

            Ok(())
        })
    }

    pub(super) fn is_pending(&self) -> bool {
        self.seq.is_some() && matches!(next(&self.bytes, self.at, Direction::Received), Some(Ok(_)))
    }

    pub(super) fn recv(&mut self, buf: &mut Vec<u8>) -> Option<Result<(), Error>> {
        let Self { bytes, at, seq } = self;

        next(bytes, *at, Direction::Received).map(|x| {
            let x = x?;

            buf.clear();
            buf.extend_from_slice(x.datagram);

            if let Some((from, to)) = *seq {
                renumber(buf, from, to);
            }

            *at = x.next;

            Ok(())
        })
    }
}
