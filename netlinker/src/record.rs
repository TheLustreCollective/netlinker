use crate::{
    Error, Transport,
    capture::{Direction, MAGIC, VERSION},
};
use std::io::{self, ErrorKind};
use tokio::io::{AsyncWrite, AsyncWriteExt};

/// A [`Transport`] that passes each datagram to the transport it wraps and
/// appends it to a capture in `W`, which `Replay::from_capture` of the
/// `replay` feature replays.
///
/// An entry that is not whole in `W` stops the recording. After a failed write
/// to `W`, each later `send`, `recv` and `finish` gives [`Error::Sink`] with the
/// kind and errno of that write. A `send` or `recv` future that is dropped while
/// it writes an entry has the same result, with [`ErrorKind::WriteZero`]: the
/// entry needed more bytes than `W` got.
pub struct Record<T, W> {
    transport: T,
    sink: W,
    entry: Entry,
}

#[derive(Clone, Copy)]
enum Entry {
    Whole,
    Torn { kind: ErrorKind, errno: Option<i32> },
}

impl Entry {
    const DROPPED: Self = Self::Torn {
        kind: ErrorKind::WriteZero,
        errno: None,
    };

    const fn whole(self) -> Result<(), Error> {
        match self {
            Self::Whole => Ok(()),
            Self::Torn { kind, errno } => Err(Error::Sink { kind, errno }),
        }
    }
}

impl From<io::Result<()>> for Entry {
    fn from(x: io::Result<()>) -> Self {
        match x {
            Ok(()) => Self::Whole,
            Err(e) => Self::Torn {
                kind: e.kind(),
                errno: e.raw_os_error(),
            },
        }
    }
}

impl<T, W: AsyncWrite + Unpin> Record<T, W> {
    /// Writes the header of the capture to `sink`.
    pub async fn start(transport: T, mut sink: W) -> Result<Self, Error> {
        let header = async {
            sink.write_all(&MAGIC).await?;

            sink.write_u8(VERSION).await
        };

        Entry::from(header.await).whole()?;

        Ok(Self {
            transport,
            sink,
            entry: Entry::Whole,
        })
    }

    /// Flushes the sink and gives back the transport and the sink.
    pub async fn finish(mut self) -> Result<(T, W), Error> {
        self.entry.whole()?;

        Entry::from(self.sink.flush().await).whole()?;

        Ok((self.transport, self.sink))
    }

    async fn append(&mut self, direction: Direction, datagram: &[u8]) -> Result<(), Error> {
        let len = datagram.len();
        let x = u32::try_from(len).map_err(|_| Error::Oversize { len })?;

        self.entry = Entry::DROPPED;

        let written = async {
            self.sink.write_u8(direction.into()).await?;

            self.sink.write_u32(x).await?;

            self.sink.write_all(datagram).await
        };

        self.entry = Entry::from(written.await);

        self.entry.whole()
    }
}

impl<T: Transport + Send, W: AsyncWrite + Unpin + Send> Transport for Record<T, W> {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        self.entry.whole()?;

        self.transport.send(datagram).await?;

        self.append(Direction::Sent, datagram).await
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        self.entry.whole()?;

        self.transport.recv(buf).await?;

        self.append(Direction::Received, buf).await
    }
    async fn try_recv(&mut self, buf: &mut Vec<u8>) -> Result<bool, Error> {
        self.entry.whole()?;

        if !self.transport.try_recv(buf).await? {
            return Ok(false);
        }

        self.append(Direction::Received, buf).await.map(|()| true)
    }
}
