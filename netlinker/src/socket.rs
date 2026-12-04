use crate::{Client, Error, Transport};
use netlink_sys::SocketAddr;
use tokio::{
    io::{Interest, unix::AsyncFd},
    runtime::Handle,
};

const KERNEL: u32 = 0;

/// A generic netlink socket for [`Client::connect`]. Each datagram takes two
/// system calls: a peek for its length, then the read into the buffer of the
/// client. A datagram from a sender other than the kernel is dropped.
pub struct Socket {
    fd: AsyncFd<netlink_sys::Socket>,
    port: u32,
}

impl Client<Socket> {
    /// A client over a new generic netlink socket, with extended and capped acks.
    ///
    /// Call it inside a Tokio runtime with I/O enabled; outside a runtime it
    /// gives [`Error::NoRuntime`].
    pub fn connect() -> Result<Self, Error> {
        Socket::open().map(Self::new)
    }
}

impl Socket {
    fn open() -> Result<Self, Error> {
        Handle::try_current().map_err(|_| Error::NoRuntime)?;

        let x = netlink_sys::Socket::new(libc::NETLINK_GENERIC as isize)?;
        let port = x.bind_auto()?.port_number();

        x.set_ext_ack(true)?;
        x.set_cap_ack(true)?;
        x.set_nonblocking(true)?;

        // SAFETY: the `AsyncFd` owns the socket and the socket owns its descriptor,
        // so the descriptor stays open and the same until the `AsyncFd` drops.
        let fd = unsafe { AsyncFd::register(x) }.map_err(std::io::Error::from)?;

        Ok(Self { fd, port })
    }

    /// The port id that the kernel gave to this socket.
    pub const fn port(&self) -> u32 {
        self.port
    }
}

impl Transport for Socket {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        let to = SocketAddr::new(KERNEL, 0);

        self.fd
            .async_io(Interest::WRITABLE, |x| x.send_to(datagram, &to, 0))
            .await?;

        Ok(())
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        loop {
            let from = self
                .fd
                .async_io(Interest::READABLE, |x| datagram(x, buf))
                .await?;

            if from == KERNEL {
                return Ok(());
            }
        }
    }
}

fn datagram(x: &netlink_sys::Socket, buf: &mut Vec<u8>) -> std::io::Result<u32> {
    let (len, _) = x.recv_from(&mut [], libc::MSG_PEEK | libc::MSG_TRUNC)?;

    buf.resize(len, 0);

    let (len, from) = x.recv_from(buf, 0)?;

    buf.truncate(len);

    Ok(from.port_number())
}

#[cfg(test)]
mod tests {
    use crate::{Client, Error};

    #[test]
    fn connect_outside_a_runtime_is_an_error() {
        assert!(matches!(Client::connect(), Err(Error::NoRuntime)));
    }
}
