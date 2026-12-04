#[derive(Clone, Debug, PartialEq)]
pub struct Count(pub u64);

impl TryFrom<u64> for Count {
    type Error = u64;

    fn try_from(x: u64) -> Result<Self, u64> {
        Ok(Self(x))
    }
}
