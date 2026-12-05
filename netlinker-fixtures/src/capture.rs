use netlinker::{Error, Transport};

pub const SENT: u8 = 1;
pub const RECEIVED: u8 = 2;

pub type Entry = (u8, Vec<u8>);

pub const HEAD: usize = 5;

pub fn entry(direction: u8, datagram: &[u8]) -> Vec<u8> {
    let len = u32::try_from(datagram.len()).expect("a short datagram");

    [&[direction][..], &len.to_be_bytes(), datagram].concat()
}

pub fn capture(entries: &[Entry]) -> Vec<u8> {
    entries.iter().fold(b"NLCP\x01".to_vec(), |mut x, (d, y)| {
        x.extend(entry(*d, y));

        x
    })
}

/// Logs each datagram that passes, as the recorder of the crate writes it.
pub struct Tap<T> {
    pub transport: T,
    pub log: Vec<Entry>,
}

impl<T> Tap<T> {
    pub const fn new(transport: T) -> Self {
        Self {
            transport,
            log: vec![],
        }
    }
}

impl<T: Transport + Send> Transport for Tap<T> {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        self.transport.send(datagram).await?;

        self.log.push((SENT, datagram.to_vec()));

        Ok(())
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        self.transport.recv(buf).await?;

        self.log.push((RECEIVED, buf.clone()));

        Ok(())
    }
}
