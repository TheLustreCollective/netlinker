use netlinker::{Error, Transport};
use std::{collections::VecDeque, io};

const HEADER: usize = 16;
const GENERIC_HEADER: [u8; 4] = [1, 1, 0, 0];

pub const CTRL: u16 = 0x10;
pub const ERROR: u16 = 2;
pub const DONE: u16 = 3;

pub const REQUEST: u16 = 0x1;
pub const ACK: u16 = 0x4;
pub const DUMP_INTR: u16 = 0x10;
pub const DUMP: u16 = 0x300;
pub const CAPPED: u16 = 0x100;
pub const ACK_TLVS: u16 = 0x200;

#[derive(Default)]
pub struct Wire {
    pub incoming: VecDeque<Vec<u8>>,
    pub sent: Vec<Vec<u8>>,
}

impl Transport for Wire {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        self.sent.push(datagram.to_vec());

        Ok(())
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        let x = self
            .incoming
            .pop_front()
            .ok_or(io::Error::from(io::ErrorKind::UnexpectedEof))?;

        buf.clear();
        buf.extend_from_slice(&x);

        Ok(())
    }

    async fn try_recv(&mut self, buf: &mut Vec<u8>) -> Result<bool, Error> {
        match self.incoming.is_empty() {
            true => Ok(false),
            false => self.recv(buf).await.map(|()| true),
        }
    }
}

pub fn message(kind: u16, flags: u16, seq: u32, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(HEADER + body.len()).expect("a short message");

    let mut x = [
        &len.to_ne_bytes()[..],
        &kind.to_ne_bytes(),
        &flags.to_ne_bytes(),
        &seq.to_ne_bytes(),
        &[0; 4],
        body,
    ]
    .concat();

    x.resize(x.len().next_multiple_of(4), 0);

    x
}

pub fn generic(kind: u16, flags: u16, seq: u32, attrs: &[u8]) -> Vec<u8> {
    message(kind, flags, seq, &[&GENERIC_HEADER[..], attrs].concat())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Io {
    Send,
    Recv,
}

pub struct Ordered {
    pub wire: Wire,
    pub order: Vec<Io>,
}

impl From<Wire> for Ordered {
    fn from(wire: Wire) -> Self {
        Self {
            wire,
            order: vec![],
        }
    }
}

impl Transport for Ordered {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        self.order.push(Io::Send);

        self.wire.send(datagram).await
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        self.order.push(Io::Recv);

        self.wire.recv(buf).await
    }
}
