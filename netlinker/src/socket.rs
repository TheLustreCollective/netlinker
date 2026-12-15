use crate::{Client, Error, Transport};
use netlink_sys::SocketAddr;
use std::os::fd::AsRawFd;
use tokio::{
    io::{Interest, unix::AsyncFd},
    runtime::Handle,
};

const KERNEL: u32 = 0;
const INT: libc::socklen_t = size_of::<libc::c_int>() as libc::socklen_t;

// The receive buffer of the LNet tools, whose dumps send datagrams above 32 KiB.
const READ: usize = 2 << 20;

/// A generic netlink socket for [`Client::connect`]. Each datagram takes one
/// system call: the read into the read buffer of the socket, from which the
/// datagram is copied into the buffer of the client. A datagram from a sender
/// other than the kernel is dropped.
///
/// A datagram larger than the read buffer is [`Error::Truncated`], and the
/// rest of the answer is lost: drop the client. The buffer is 2 MiB unless
/// [`SocketOptions::read_buffer`] sets it; memory that a read does not reach
/// is not touched.
pub struct Socket {
    fd: AsyncFd<netlink_sys::Socket>,
    port: u32,
    read: Vec<u8>,
}

/// The options of the socket that [`Client::connect_with`] opens. An option that
/// is not set keeps the kernel default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SocketOptions {
    receive_buffer: Option<usize>,
    read_buffer: Option<usize>,
    port: Port,
}

/// The port id of a socket. Each message that the kernel sends to the socket
/// holds it, so a capture of a socket with a fixed port is the same each time.
///
/// The kernel gives the first socket of a process the process id, and each
/// other socket a number that is negative as a signed 32-bit value. A number
/// above the largest process id (4,194,304) and below 2^31 is thus never one
/// that the kernel gives to a socket.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Port {
    #[default]
    Kernel,
    Fixed(u32),
}

impl SocketOptions {
    /// Asks for a receive buffer of `bytes`. A large dump needs more than the
    /// default (`net.core.rmem_default`), or a read fails with `ENOBUFS`.
    ///
    /// With `CAP_NET_ADMIN` the socket gets the size it asks for. Without it, the
    /// kernel caps the size at `net.core.rmem_max` and gives no error, so read
    /// the size that the socket got with [`Socket::receive_buffer`].
    #[must_use]
    pub const fn receive_buffer(self, bytes: usize) -> Self {
        Self {
            receive_buffer: Some(bytes),
            ..self
        }
    }

    /// Sets the read buffer of the socket to `bytes`: the largest datagram
    /// that the socket reads. The default is 2 MiB.
    #[must_use]
    pub const fn read_buffer(self, bytes: usize) -> Self {
        Self {
            read_buffer: Some(bytes),
            ..self
        }
    }

    #[must_use]
    pub const fn port(self, port: Port) -> Self {
        Self { port, ..self }
    }
}

impl Client<Socket> {
    /// A client over a new generic netlink socket, with extended and capped acks.
    /// [`Client::connect_with`] opens one with [`SocketOptions`].
    ///
    /// Call it inside a Tokio runtime with I/O enabled; outside a runtime it
    /// gives [`Error::NoRuntime`].
    pub fn connect() -> Result<Self, Error> {
        Self::connect_with(SocketOptions::default())
    }

    /// A client as [`Client::connect`] gives, over a socket with `options`.
    pub fn connect_with(options: SocketOptions) -> Result<Self, Error> {
        Socket::open(options).map(Self::new)
    }
}

impl Socket {
    fn open(options: SocketOptions) -> Result<Self, Error> {
        Handle::try_current().map_err(|_| Error::NoRuntime)?;

        let mut x = netlink_sys::Socket::new(libc::NETLINK_GENERIC as isize)?;
        let port = bind(&mut x, options.port)?;

        x.set_ext_ack(true)?;
        x.set_cap_ack(true)?;
        x.set_nonblocking(true)?;

        if let Some(bytes) = options.receive_buffer {
            receive_buffer(&x, bytes)?;
        }

        // SAFETY: the `AsyncFd` owns the socket and the socket owns its descriptor,
        // so the descriptor stays open and the same until the `AsyncFd` drops.
        let fd = unsafe { AsyncFd::register(x) }.map_err(std::io::Error::from)?;

        Ok(Self {
            fd,
            port,
            read: vec![0; options.read_buffer.unwrap_or(READ)],
        })
    }

    /// The port id that the kernel gave to this socket.
    pub const fn port(&self) -> u32 {
        self.port
    }

    /// The receive buffer size in bytes that the kernel reports now. Linux
    /// reports twice the size that was set, for its own bookkeeping.
    pub fn receive_buffer(&self) -> Result<usize, Error> {
        Ok(self.fd.get_ref().get_rx_buf_sz()?)
    }
}

fn bind(x: &mut netlink_sys::Socket, port: Port) -> Result<u32, Error> {
    match port {
        Port::Kernel => Ok(x.bind_auto()?.port_number()),
        Port::Fixed(port) => match x.bind(&SocketAddr::new(port, 0)) {
            Err(e) if e.raw_os_error() == Some(libc::EADDRINUSE) => Err(Error::PortInUse { port }),
            other => other.map(|()| port).map_err(Error::from),
        },
    }
}

fn receive_buffer(x: &netlink_sys::Socket, bytes: usize) -> std::io::Result<()> {
    match force(x, bytes) {
        Err(e) if e.raw_os_error() == Some(libc::EPERM) => x.set_rx_buf_sz(bytes),
        other => other,
    }
}

fn force(x: &netlink_sys::Socket, bytes: usize) -> std::io::Result<()> {
    let bytes = libc::c_int::try_from(bytes)
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;

    // SAFETY: the pointer is to a live `c_int` and the length is its size, and the
    // socket owns the descriptor for the length of the call.
    let done = unsafe {
        libc::setsockopt(
            x.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_RCVBUFFORCE,
            (&raw const bytes).cast(),
            INT,
        )
    };

    if done < 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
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
            let (len, from) = self
                .fd
                .async_io(Interest::READABLE, |x| {
                    x.recv_from(&mut self.read, libc::MSG_TRUNC)
                })
                .await?;

            if from.port_number() == KERNEL {
                return copy(&self.read, len, buf);
            }
        }
    }

    async fn try_recv(&mut self, buf: &mut Vec<u8>) -> Result<bool, Error> {
        loop {
            let (len, from) = match self
                .fd
                .get_ref()
                .recv_from(&mut self.read, libc::MSG_TRUNC | libc::MSG_DONTWAIT)
            {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(false),
                x => x?,
            };

            if from.port_number() == KERNEL {
                return copy(&self.read, len, buf).map(|()| true);
            }
        }
    }
}

fn copy(read: &[u8], len: usize, buf: &mut Vec<u8>) -> Result<(), Error> {
    let x = read.get(..len).ok_or(Error::Truncated {
        set: "netlink datagram",
        need: len,
        have: read.len(),
    })?;

    buf.clear();

    buf.extend_from_slice(x);

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{Client, Error};

    #[test]
    fn connect_outside_a_runtime_is_an_error() {
        assert!(matches!(Client::connect(), Err(Error::NoRuntime)));
    }
}
