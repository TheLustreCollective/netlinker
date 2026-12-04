# netlinker

The runtime for the generic netlink code that
[`netlinker-build`](../netlinker-build) generates from YNL specs. Its only
dependency is `thiserror`. It doesn't open sockets. Its async `Client` runs
over any `Transport`, and the traits below also work without the client.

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
next request. The generator wraps these two calls in one method for each
operation, as `<Family>Client`.

A negative errno from the kernel is `Error::Kernel`, with the extended ack
text when the kernel sent one. A dump with the interrupted flag gives
`Error::Interrupted` at that message. A transport failure is
`Error::Transport`.

`Replay` is a `Transport` for tests. It answers each request with the next
answer of its script (a family id, a typed reply, an ack, a kernel error or a
dump in parts) and keeps the requests that it received.
A typed reply needs the reply encoders, which the generator writes with
`build_server(true)`.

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
you pass in. The `netlinker-bench` crate counts this with hotpath:

```sh
cargo bench -p netlinker-bench --bench decode --features hotpath-alloc -- counts counts.json
```

## Wire format

Attribute headers are native endian, 4-byte aligned. `NLA_F_NESTED` is set on
every nest a request writes and ignored on read. `uint` and `sint` accept 4 or
8 bytes on read, and write 4 when the value fits.
