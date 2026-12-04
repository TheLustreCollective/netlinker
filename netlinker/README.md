# netlinker

The runtime for the generic netlink code that
[`netlinker-build`](../netlinker-build) generates from YNL specs. It has one
dependency (`thiserror`), no socket and no async.

## The generated code and its traits

| trait | on | gives |
| --- | --- | --- |
| `Family` | the family marker | `NAME` and `VERSION` for the genetlink header |
| `Decode<'a>` | a reply record | `decode(payload) -> Result<Self, Error>`, one pass, borrows strings and binaries |
| `Encode` | a request | `encode(&self, &mut Vec<u8>) -> Result<(), Error>` |
| `Request` | a request | `Family`, `COMMAND` and the reply type `Reply<'a>` |
| `Do`, `Dump` | a request | the modes that the operation has |

The payload is the attribute area of one message: after the netlink header
and the genetlink header. A transport that you write sends a request and
decodes its replies with these traits only:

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

`Socket`, `REQUEST`, `ACK` and `DUMP` stand for your transport.

## Errors

Each decode error names the attribute set and, where there is one, the
attribute: `device.id: length 2, need 4`, `device: unknown attribute 30`,
`device.counter: more than once`, `device.mode: missing`. A value that a typed
field refuses (an enum or a `field_type`) is `Error::Refused`, which holds the
wire value: `device.mode: the target type refuses the value 9`.

A record refuses an attribute that it does not name, unless the generator ran
with `unknown_attributes(Unknown::Ignore)`. Pad attributes are always skipped.

## Allocations

A decoder allocates only for its non-empty `multi-attr` fields (one `Vec` each, and its growth). A
request encodes into the buffer that you give it. The `netlinker-bench` crate
counts this with hotpath:

```sh
cargo bench -p netlinker-bench --bench decode --features hotpath-alloc -- counts counts.json
```

## Wire format

Attribute headers are native endian, 4-byte aligned. `NLA_F_NESTED` is set on
a nest that a request writes and ignored on read. `uint` and `sint` read 4 or 8
bytes and write the smallest of the two.
