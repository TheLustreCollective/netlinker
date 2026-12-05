use crate::Error;

pub(crate) const MAGIC: [u8; 4] = *b"NLCP";
pub(crate) const VERSION: u8 = 1;
pub(crate) const HEAD: usize = MAGIC.len() + 1;
const ENTRY: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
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

pub(crate) struct Entry<'a> {
    pub(crate) direction: Direction,
    pub(crate) datagram: &'a [u8],
    pub(crate) next: usize,
}

pub(crate) fn head(bytes: &[u8]) -> Result<(), Error> {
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

pub(crate) fn entry(bytes: &[u8], at: usize) -> Option<Result<Entry<'_>, Error>> {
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
