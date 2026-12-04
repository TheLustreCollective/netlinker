#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port(pub u16);

impl TryFrom<u16> for Port {
    type Error = u16;

    fn try_from(x: u16) -> Result<Self, u16> {
        match x {
            0 => Err(x),
            _ => Ok(Self(x)),
        }
    }
}

impl From<Port> for u16 {
    fn from(x: Port) -> Self {
        x.0
    }
}
