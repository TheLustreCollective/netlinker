use crate::{Attrs, Error};

pub trait Family {
    const NAME: &'static str;
    const VERSION: u8;

    /// The commands of the event operations of the family. A dump skips a
    /// message with one of these commands.
    const EVENTS: &'static [u8] = &[];

    /// The operations of the spec of the family, one row for each mode, in
    /// spec order.
    const OPERATIONS: &'static [Operation] = &[];
}

/// One mode of one operation of a family spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Operation {
    /// The name of the operation as the spec writes it.
    pub name: &'static str,
    pub command: u8,
    pub kind: OperationKind,
    pub permission: Permission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OperationKind {
    Do,
    Dump,
    /// A message that the kernel sends with no request: an `event` or a
    /// `notify` operation of the spec.
    Event,
}

/// The permission that the kernel needs before it runs the operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    None,
    /// `CAP_NET_ADMIN` in the first user namespace (`admin-perm`).
    Admin,
    /// `CAP_NET_ADMIN` in the user namespace of the network namespace
    /// (`uns-admin-perm`).
    NamespaceAdmin,
}

pub trait Decode<'a>: Sized {
    fn decode(payload: &'a [u8]) -> Result<Self, Error>;
}

pub trait Encode {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error>;
}

pub trait Request: Encode {
    type Family: Family;
    type Reply<'a>: Decode<'a>;

    const COMMAND: u8;
}

pub trait Do: Request {
    /// True when the request asks for an ACK, and the ACK ends the call. A
    /// generated `Do` sets it to false when the operation has reply attributes
    /// and the family has no event operations: the reply, or an error
    /// message, ends the call. The C client of the spec follows the same rule.
    const ACK: bool = true;
}

pub trait Dump: Request {}

impl Decode<'_> for () {
    fn decode(payload: &[u8]) -> Result<Self, Error> {
        match Attrs::new("no reply", payload).next() {
            None => Ok(()),
            Some(Err(e)) => Err(e),
            Some(Ok(x)) => Err(Error::Unknown {
                set: "no reply",
                kind: x.kind(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Family;

    enum Hand {}

    impl Family for Hand {
        const NAME: &'static str = "hand";
        const VERSION: u8 = 1;
    }

    #[test]
    fn a_hand_written_family_has_no_operations() {
        assert_eq!(Hand::OPERATIONS, &[]);
    }
}
