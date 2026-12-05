use crate::{
    Error, Transport,
    capture::{Direction, MAGIC, VERSION},
};
use tokio::io::{AsyncWrite, AsyncWriteExt};

/// A [`Transport`] that passes each datagram to the transport it wraps and
/// appends it to a capture in `W`, which
/// [`Replay::from_capture`](crate::Replay::from_capture) replays.
pub struct Record<T, W> {
    transport: T,
    sink: W,
}

impl<T, W: AsyncWrite + Unpin> Record<T, W> {
    /// Writes the header of the capture to `sink`.
    pub async fn start(transport: T, mut sink: W) -> Result<Self, Error> {
        sink.write_all(&MAGIC).await.map_err(sink_error)?;
        sink.write_u8(VERSION).await.map_err(sink_error)?;

        Ok(Self { transport, sink })
    }

    /// Flushes the sink and gives back the transport and the sink.
    pub async fn finish(mut self) -> Result<(T, W), Error> {
        self.sink.flush().await.map_err(sink_error)?;

        Ok((self.transport, self.sink))
    }

    async fn append(&mut self, direction: Direction, datagram: &[u8]) -> Result<(), Error> {
        let len = datagram.len();
        let x = u32::try_from(len).map_err(|_| Error::Oversize { len })?;

        self.sink
            .write_u8(direction.into())
            .await
            .map_err(sink_error)?;
        self.sink.write_u32(x).await.map_err(sink_error)?;
        self.sink.write_all(datagram).await.map_err(sink_error)
    }
}

fn sink_error(e: std::io::Error) -> Error {
    Error::Sink {
        kind: e.kind(),
        errno: e.raw_os_error(),
    }
}

impl<T: Transport + Send, W: AsyncWrite + Unpin + Send> Transport for Record<T, W> {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        self.transport.send(datagram).await?;

        self.append(Direction::Sent, datagram).await
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        self.transport.recv(buf).await?;

        self.append(Direction::Received, buf).await
    }
}
