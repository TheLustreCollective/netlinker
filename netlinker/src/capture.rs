pub(crate) const MAGIC: [u8; 4] = *b"NLCP";
pub(crate) const VERSION: u8 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Sent,
    Received,
}

#[cfg(feature = "replay")]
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

#[cfg(all(feature = "record", target_os = "linux"))]
impl From<Direction> for u8 {
    fn from(x: Direction) -> Self {
        match x {
            Direction::Sent => 1,
            Direction::Received => 2,
        }
    }
}
