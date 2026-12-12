use crate::Error;

const MAGIC: [u8; 4] = *b"NLCP";
const VERSION: u8 = 1;
const ENTRY: usize = 5;

pub const HEAD: [u8; 5] = [MAGIC[0], MAGIC[1], MAGIC[2], MAGIC[3], VERSION];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Sent,
    Received,
}

impl From<Direction> for u8 {
    fn from(x: Direction) -> Self {
        match x {
            Direction::Sent => 1,
            Direction::Received => 2,
        }
    }
}

/// Fails with [`Error::Oversize`] because the entry stores the length in 32 bits.
pub fn entry_head(direction: Direction, datagram: &[u8]) -> Result<[u8; ENTRY], Error> {
    let len = datagram.len();

    let [l0, l1, l2, l3] = u32::try_from(len)
        .map_err(|_| Error::Oversize { len })?
        .to_be_bytes();

    Ok([direction.into(), l0, l1, l2, l3])
}

#[cfg(feature = "replay")]
pub use crate::capture::read::{Entries, Entry, entries};

#[cfg(feature = "replay")]
mod read {
    use crate::{
        Error,
        capture::{Direction, ENTRY, HEAD, MAGIC, VERSION},
    };

    impl TryFrom<u8> for Direction {
        type Error = u8;

        fn try_from(x: u8) -> Result<Self, u8> {
            match x {
                1 => Ok(Self::Sent),
                2 => Ok(Self::Received),
                x => Err(x),
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Entry<'a> {
        pub direction: Direction,
        pub datagram: &'a [u8],
    }

    #[derive(Clone, Debug)]
    pub struct Entries<'a> {
        bytes: &'a [u8],
        at: usize,
    }

    pub fn entries(capture: &[u8]) -> Result<Entries<'_>, Error> {
        let [m0, m1, m2, m3, version] = capture.first_chunk::<5>().ok_or(Error::Truncated {
            set: "capture",
            need: HEAD.len(),
            have: capture.len(),
        })?;

        if [*m0, *m1, *m2, *m3] != MAGIC {
            return Err(Error::Magic);
        }

        if *version != VERSION {
            return Err(Error::CaptureVersion { version: *version });
        }

        Ok(Entries {
            bytes: capture,
            at: HEAD.len(),
        })
    }

    impl<'a> Entries<'a> {
        pub(crate) const fn at(&self) -> usize {
            self.at
        }

        pub(crate) const fn from(bytes: &'a [u8], at: usize) -> Self {
            Self { bytes, at }
        }

        pub fn rest(&self) -> &'a [u8] {
            self.bytes.get(self.at..).unwrap_or_default()
        }

        fn split(&self) -> Option<Result<(Entry<'a>, usize), Error>> {
            let at = self.at;

            let (byte, rest) = self.rest().split_first()?;

            let Ok(direction) = Direction::try_from(*byte) else {
                return Some(Err(Error::Direction { at, byte: *byte }));
            };

            let (len, rest) = rest.split_first_chunk::<4>()?;
            let len = usize::try_from(u32::from_be_bytes(*len)).ok()?;
            let datagram = rest.get(..len)?;

            Some(Ok((
                Entry {
                    direction,
                    datagram,
                },
                at.saturating_add(ENTRY + len),
            )))
        }
    }

    impl<'a> Iterator for Entries<'a> {
        type Item = Result<Entry<'a>, Error>;

        fn next(&mut self) -> Option<Self::Item> {
            match self.split()? {
                Ok((x, next)) => {
                    self.at = next;

                    Some(Ok(x))
                }
                Err(e) => {
                    self.at = self.bytes.len();

                    Some(Err(e))
                }
            }
        }
    }
}
