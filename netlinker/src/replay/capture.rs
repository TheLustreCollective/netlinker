use crate::{
    Error,
    capture::{Direction, Entries, Entry, entries},
    wire::{HEADER, frame},
};
use std::{ops::Range, sync::Arc};

const SEQ: Range<usize> = 8..12;

#[derive(Default)]
pub(super) struct Capture {
    bytes: Arc<[u8]>,
    at: usize,
    seq: Option<(u32, u32)>,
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

fn check(bytes: &[u8]) -> Result<usize, Error> {
    let xs = entries(bytes)?;
    let at = xs.at();

    for x in xs {
        let x = x?;

        if x.direction == Direction::Sent && x.datagram.len() < HEADER {
            return Err(Error::Truncated {
                set: "recorded request",
                need: HEADER,
                have: x.datagram.len(),
            });
        }
    }

    Ok(at)
}

fn next(
    bytes: &[u8],
    at: usize,
    direction: Direction,
) -> Option<Result<(Entry<'_>, usize), Error>> {
    let mut xs = Entries::from(bytes, at);

    xs.next()
        .map(|x| x.map(|x| (x, xs.at())))
        .filter(|x| x.as_ref().map_or(true, |(x, _)| x.direction == direction))
}

impl Capture {
    pub(super) fn new(bytes: Arc<[u8]>) -> Result<Self, Error> {
        let at = check(&bytes)?;

        Ok(Self {
            bytes,
            at,
            seq: None,
        })
    }

    pub(super) fn send(&mut self, live: &[u8]) -> Option<Result<(), Error>> {
        let Self { bytes, at, seq: to } = self;

        next(bytes, *at, Direction::Sent).map(|x| {
            let (x, next) = x?;

            if let Some(byte) = differs(x.datagram, live) {
                return Err(Error::Diverged {
                    at: byte,
                    recorded: x.datagram.to_vec(),
                    live: live.to_vec(),
                });
            }

            *to = seq(x.datagram).zip(seq(live));
            *at = next;

            Ok(())
        })
    }

    pub(super) fn is_pending(&self) -> bool {
        self.seq.is_some() && matches!(next(&self.bytes, self.at, Direction::Received), Some(Ok(_)))
    }

    pub(super) fn recv(&mut self, buf: &mut Vec<u8>) -> Option<Result<(), Error>> {
        let Self { bytes, at, seq } = self;

        next(bytes, *at, Direction::Received).map(|x| {
            let (x, next) = x?;

            buf.clear();
            buf.extend_from_slice(x.datagram);

            if let Some((from, to)) = *seq {
                renumber(buf, from, to);
            }

            *at = next;

            Ok(())
        })
    }
}
