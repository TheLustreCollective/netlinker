use crate::Error;

pub(crate) const MAGIC: [u8; 4] = *b"NLCP";
pub(crate) const VERSION: u8 = 1;
const HEAD: usize = MAGIC.len() + 1;
const ENTRY: usize = 5;

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Sent,
    Received,
}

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

impl From<Direction> for u8 {
    fn from(x: Direction) -> Self {
        match x {
            Direction::Sent => 1,
            Direction::Received => 2,
        }
    }
}

pub(crate) struct Entries<'a> {
    rest: &'a [u8],
    at: usize,
}

pub(crate) fn entries(bytes: &[u8]) -> Result<Entries<'_>, Error> {
    let ([m0, m1, m2, m3, version], rest) =
        bytes.split_first_chunk::<HEAD>().ok_or(Error::Truncated {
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

    Ok(Entries { rest, at: HEAD })
}

impl<'a> Iterator for Entries<'a> {
    type Item = Result<(Direction, &'a [u8]), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let (byte, rest) = self.rest.split_first()?;

        let Ok(direction) = Direction::try_from(*byte) else {
            self.rest = &[];

            return Some(Err(Error::Direction {
                at: self.at,
                byte: *byte,
            }));
        };

        let (len, rest) = rest.split_first_chunk::<4>()?;
        let len = usize::try_from(u32::from_be_bytes(*len)).ok()?;
        let datagram = rest.get(..len)?;

        self.rest = rest.get(len..)?;
        self.at = self.at.saturating_add(ENTRY + len);

        Some(Ok((direction, datagram)))
    }
}
