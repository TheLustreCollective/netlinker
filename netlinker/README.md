# netlinker

[![crates.io](https://img.shields.io/crates/v/netlinker.svg)](https://crates.io/crates/netlinker)
[![docs.rs](https://img.shields.io/docsrs/netlinker)](https://docs.rs/netlinker)

The runtime for the generic netlink code that
[`netlinker-build`](https://docs.rs/netlinker-build) generates from YNL specs.
With its default features the only dependency is `thiserror` and the crate
opens no socket. Its async `Client` runs over any `Transport`, and the traits
below also work without the client. The `transport` feature adds a socket
transport for Linux and a recorder of sessions for each OS. The `capture`
feature adds the replay of a recorded session, for tests.

```sh
cargo add netlinker --features transport
cargo add --build netlinker-build
```

The generated code calls this crate, so give the two crates the same version.

## The generated code and its traits

| trait | on | gives |
| --- | --- | --- |
| `Family` | the family marker | `NAME` and `VERSION` for the genetlink header |
| `Decode<'a>` | a reply record | `decode(payload) -> Result<Self, Error>`, one pass, borrows strings and binaries |
| `Encode` | a request, and a reply record when the generator had `build_server(true)` | `encode(&self, &mut Vec<u8>) -> Result<(), Error>` |
| `Request` | a request | `Family`, `COMMAND` and the reply type `Reply<'a>` |
| `Do`, `Dump` | a request | the modes that the operation has |

The payload is the attribute area of one message, the part after the netlink
and genetlink headers. You write the transport, and these traits are all it
needs to send a request and decode the replies:

```rust,ignore
use netlinker::{Decode, Do, Dump, Error, Family, Request};

fn send<R: Request>(socket: &mut Socket, request: &R, flags: u16) -> Result<(), Error> {
    let mut payload = vec![];

    request.encode(&mut payload)?;

    socket.send(R::Family::NAME, R::Family::VERSION, R::COMMAND, flags, &payload)
}

fn r#do<'r, R: Do>(socket: &'r mut Socket, request: &R) -> Result<R::Reply<'r>, Error> {
    send(socket, request, REQUEST | ACK)?;

    R::Reply::decode(socket.receive()?)
}

fn dump<R: Dump>(socket: &mut Socket, request: &R, mut each: impl FnMut(R::Reply<'_>)) -> Result<(), Error> {
    send(socket, request, REQUEST | DUMP)?;

    while let Some(payload) = socket.next()? {
        each(R::Reply::decode(payload)?);
    }

    Ok(())
}
```

`Socket`, `REQUEST`, `ACK` and `DUMP` stand in for your transport.

## The client

`Client<T: Transport>` frames each request, looks up the family id once by
name, and reads the replies:

```rust,ignore
use netlinker::{Client, Error};

let mut genl = Client::new(socket);
let device = genl.call(&GetDoRequest { id: 7 }).await?;
let mut devices = genl.dump(&GetDumpRequest).await?;

while let Some(x) = devices.next().await? {
    println!("{}", x.name);
}
```

`call` sets the ack flag and gives the reply after the ack. `dump` gives a
cursor: each reply borrows from the client's receive buffer, so it lives until
the next call to `next`. A dump that you leave is read to its end before the
next request. A transport or parse error in that read is the result of the next
request, which was not sent. The generator wraps these two calls in one method
for each operation, as `<Family>Client`.

A negative errno from the kernel is `Error::Kernel`, with the extended ack
text when the kernel sent one. A dump with the interrupted flag gives
`Error::Interrupted` at that message. A transport failure is
`Error::Transport`.

`Replay` is a `Transport` for tests. It answers each request with the next
answer of its script (a family id, a typed reply, an ack, a kernel error or a
dump in parts) and keeps the requests that it received.
A typed reply needs the reply encoders, which the generator writes with
`build_server(true)`.

## The socket transport

With the `transport` feature on Linux, `Client::connect()` opens a generic
netlink socket and gives a `Client<Socket>`:

```rust,ignore
use netlinker::Client;

let mut genl = Client::connect()?;
let mut nlctrl = NlctrlClient::new(&mut genl);
```

The socket is the plain socket of `netlink-sys` under a Tokio `AsyncFd`, so
`connect` needs a Tokio runtime with I/O enabled. Outside a runtime it gives
`Error::NoRuntime`. The socket has extended acks on, so a kernel error comes
with its text, and capped acks on, so an error does not echo the request.

`Client::connect_with` opens the socket with `SocketOptions`. A large dump can
need a receive buffer larger than the kernel default (`net.core.rmem_default`),
or a read fails with `ENOBUFS`:

```rust,ignore
use netlinker::{Client, SocketOptions};

let mut genl = Client::connect_with(SocketOptions::default().receive_buffer(4 << 20))?;
let bytes = genl.transport().receive_buffer()?;
```

The socket asks first with `SO_RCVBUFFORCE`, which needs `CAP_NET_ADMIN`.
Without that capability it asks with `SO_RCVBUF`, and the kernel caps the size
at `net.core.rmem_max` with no error. `Socket::receive_buffer` gives the size
that the socket got. Linux reports twice the size that was set.

Each datagram takes two system calls. The first peeks at the datagram for its
length, and the second reads it into the receive buffer of the client, which
grows to that length when it is too short. No datagram gets a buffer of its
own. A datagram from a sender other than the kernel (port id 0) is dropped.
A read that fails with `ENOBUFS` or another OS error is `Error::Transport`
with the errno.

The client has one owner and starts no task. On another OS the feature adds
only `Record`, so the crate builds there with all features on.

## Record and replay

With the `transport` feature, `Record` wraps a transport and records the
session to a Tokio `AsyncWrite` sink that you give. It appends each datagram to
the sink as the datagram passes, and keeps no log in memory. `Record::start`
writes the header of the capture. `Record::finish` flushes the sink and gives
back the transport and the sink. A write error of the sink is `Error::Sink`,
the result of the request that was in progress. A transport error is not
recorded.

`Replay::from_capture` needs the `capture` feature, and so do the errors that
only a capture can give: `Error::Magic`, `Error::CaptureVersion`,
`Error::Direction` and `Error::Diverged`. Turn it on for the tests only:

```sh
cargo add --dev netlinker --features capture
```

With the feature off, `Error` has no such variant, and a decode costs no more
than without the replay. `Record` needs only `transport`.

The replay answers each request with
the datagrams that were received after the recorded request, up to the next
one. It shares the bytes of the capture, with no copy when you give an
`Arc<[u8]>`, and copies one datagram into the buffer of each read. A live
request must be equal to the recorded one, apart from the sequence number of
its netlink header. Else the request gives `Error::Diverged`, with the first
byte that differs and the two datagrams. Each message of a reply that has the
recorded sequence number gets the sequence number of the live request.

```rust,ignore
use netlinker::{Client, Record, Replay};

let socket = Client::connect()?.into_transport();
let file = tokio::fs::File::create("session.nlcp").await?;
let mut genl = Client::new(Record::start(socket, file).await?);

genl.call(&GetDoRequest { id: 7 }).await?;

let (_, file) = genl.into_transport().finish().await?;

let mut genl = Client::new(Replay::from_capture(std::fs::read("session.nlcp")?)?);
let device = genl.call(&GetDoRequest { id: 7 }).await?;
```

The [capture example](https://github.com/TheLustreCollective/netlinker/blob/main/examples/examples/capture.rs)
records a session over a scripted `Replay` and replays it:
`cargo run --example capture`.

A capture holds each byte that the kernel sent, such as names, addresses and
the state of the machine. Treat a capture of a real machine as private data.

A capture is a header of 5 bytes, then one entry for each datagram:

| bytes | holds |
| --- | --- |
| 4 | the magic `NLCP` |
| 1 | the format version, 1 |
| 1 | the direction of the entry: 1 sent, 2 received |
| 4 | the length of the datagram, big endian |
| length | the datagram, with all its headers, as the transport saw it |

The datagrams keep the byte order of the machine that recorded them, because
netlink is native endian. A received datagram can hold more than one message.
Bad magic is `Error::Magic`, another version is `Error::CaptureVersion`, and
another direction byte is `Error::Direction`. A capture cut short replays its
whole entries, and the first request or read past the cut gives
`Error::Transport` with `UnexpectedEof`, as a script that runs out does. A
capture shorter than its header is `Error::Truncated`.

## Errors

Every decode error names the attribute set and, when one is involved, the
attribute: `device.id: length 2, need 4`, `device: unknown attribute 30`,
`device.counter: more than once`, `device.mode: missing`. When a typed field
(an enum or a `field_type`) rejects a value, you get `Error::Refused` with the
wire value in it: `device.mode: the target type refuses the value 9`.

A record rejects any attribute it doesn't name, unless you generated it with
`unknown_attributes(Unknown::Ignore)`. Pad attributes are always skipped.

## Allocations

A decoder only allocates for `multi-attr` fields that have entries. Each one
gets a `Vec`, which grows as entries arrive. A request encodes into the buffer
you pass in. The
[`netlinker-bench`](https://github.com/TheLustreCollective/netlinker/tree/main/netlinker-bench)
crate of the repository counts this with hotpath:

```sh
cargo bench -p netlinker-bench --bench decode --features hotpath-alloc -- counts counts.json
```

## Wire format

Attribute headers are native endian, 4-byte aligned. `NLA_F_NESTED` is set on
every nest a request writes and ignored on read. `uint` and `sint` accept 4 or
8 bytes on read, and write 4 when the value fits.
