use crate::{
    Decode, Do, Dump, Encode, Error, Family, Request,
    wire::{
        ACK, CTRL, CTRL_GET_FAMILY, CTRL_VERSION, Command, DONE, DUMP, DUMP_INTR, ERROR, FamilyId,
        Lookup, REQUEST, frame, request,
    },
};
use std::{collections::BTreeMap, marker::PhantomData, ops::Range};

const ENOENT: i32 = 2;

/// Sends and receives whole netlink datagrams: a socket, or `Replay` of the `replay` feature in tests.
pub trait Transport {
    /// Sends one datagram that holds one request.
    fn send(&mut self, datagram: &[u8]) -> impl Future<Output = Result<(), Error>> + Send;

    /// Replaces the contents of `buf` with the next datagram from the kernel.
    ///
    /// A transport must drop a datagram whose sender port id is not 0. The client
    /// matches a reply by its sequence number and cannot see the sender.
    fn recv(&mut self, buf: &mut Vec<u8>) -> impl Future<Output = Result<(), Error>> + Send;
}

enum Stream {
    Idle,
    Dump {
        seq: u32,
        family: u16,
        events: &'static [u8],
        at: usize,
    },
}

/// A generic netlink client over a [`Transport`]. It looks up each family id once
/// and reads each reply into its own buffer, so a reply borrows from the client.
pub struct Client<T> {
    transport: T,
    seq: u32,
    families: BTreeMap<&'static str, u16>,
    send: Vec<u8>,
    recv: Vec<u8>,
    ack: Vec<u8>,
    stream: Stream,
}

impl<T: Transport> Client<T> {
    /// A client with no family ids yet.
    pub const fn new(transport: T) -> Self {
        Self {
            transport,
            seq: 0,
            families: BTreeMap::new(),
            send: vec![],
            recv: vec![],
            ack: vec![],
            stream: Stream::Idle,
        }
    }

    /// The transport, for example to read the requests that a `Replay` kept.
    pub const fn transport(&self) -> &T {
        &self.transport
    }

    /// Gives back the transport, for example to finish a recording.
    pub fn into_transport(self) -> T {
        self.transport
    }

    /// Sends a `do` request with the ack flag and gives its reply after the ack.
    ///
    /// It can return an error of a dump that the caller left, as [`Client::dump`] says.
    pub async fn call<R: Do>(&mut self, request: &R) -> Result<R::Reply<'_>, Error> {
        let x = self.command::<R>(REQUEST | ACK).await?;

        match self.exchange(x, request).await? {
            None => R::Reply::decode(&[]),
            Some(x) => R::Reply::decode(self.slice(x)?),
        }
    }

    /// Sends a `dump` request and gives a cursor over its replies.
    ///
    /// A socket runs one dump at a time, so the next request first reads a dump
    /// that the caller left to its end. An error of that dump, other than
    /// [`Error::Interrupted`] and [`Error::Kernel`], is then the result of the
    /// next request, which was not sent and can be sent again. A caller that puts a
    /// timeout on a dump must drop the client after the timeout.
    pub async fn dump<R: Dump>(&mut self, request: &R) -> Result<Replies<'_, T, R>, Error> {
        let x = self.command::<R>(REQUEST | DUMP).await?;
        let seq = self.send(x, request).await?;

        self.recv.clear();

        self.stream = Stream::Dump {
            seq,
            family: x.family,
            events: <R::Family as Family>::EVENTS,
            at: 0,
        };

        Ok(Replies {
            client: self,
            request: PhantomData,
        })
    }

    async fn command<R: Request>(&mut self, flags: u16) -> Result<Command, Error> {
        Ok(Command {
            family: self.family(<R::Family as Family>::NAME).await?,
            command: R::COMMAND,
            version: <R::Family as Family>::VERSION,
            flags,
        })
    }

    async fn family(&mut self, name: &'static str) -> Result<u16, Error> {
        if let Some(x) = self.families.get(name) {
            return Ok(*x);
        }

        let lookup = Command {
            family: CTRL,
            command: CTRL_GET_FAMILY,
            version: CTRL_VERSION,
            flags: REQUEST | ACK,
        };

        let reply = self
            .exchange(lookup, &Lookup(name))
            .await
            .map_err(|e| match e {
                Error::Kernel { errno: ENOENT, .. } => Error::NoFamily { name },
                e => e,
            })?;

        let FamilyId(id) = match reply {
            None => FamilyId::decode(&[])?,
            Some(x) => FamilyId::decode(self.slice(x)?)?,
        };

        self.families.insert(name, id);

        Ok(id)
    }

    async fn send(&mut self, x: Command, payload: &impl Encode) -> Result<u32, Error> {
        self.drain().await?;

        self.seq = self.seq.wrapping_add(1);

        request(&mut self.send, x, self.seq, payload)?;

        self.transport.send(&self.send).await?;

        Ok(self.seq)
    }

    async fn exchange(
        &mut self,
        x: Command,
        payload: &impl Encode,
    ) -> Result<Option<Range<usize>>, Error> {
        let seq = self.send(x, payload).await?;
        let mut reply = None;

        loop {
            let buf = match reply {
                None => &mut self.recv,
                Some(_) => &mut self.ack,
            };

            self.transport.recv(buf).await?;

            if acked(buf, seq, x.family, &mut reply)? {
                return Ok(reply);
            }
        }
    }

    async fn drain(&mut self) -> Result<(), Error> {
        while let Stream::Dump { .. } = self.stream {
            match self.record().await {
                Ok(_) | Err(Error::Interrupted | Error::Kernel { .. }) => {}
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }

    async fn record(&mut self) -> Result<Option<Range<usize>>, Error> {
        loop {
            let Stream::Dump {
                seq,
                family,
                events,
                at,
            } = self.stream
            else {
                return Ok(None);
            };

            let Some(x) = frame(&self.recv, at) else {
                self.transport.recv(&mut self.recv).await?;

                self.stream = Stream::Dump {
                    seq,
                    family,
                    events,
                    at: 0,
                };

                continue;
            };

            let next = x.as_ref().map_or(self.recv.len(), |x| x.next);

            self.stream = Stream::Dump {
                seq,
                family,
                events,
                at: next,
            };

            let x = x?;

            if x.seq != seq {
                continue;
            }

            let interrupted = x.flags & DUMP_INTR != 0;

            let event = x.command().is_some_and(|x| events.contains(&x));

            if x.kind == family && event && !interrupted {
                continue;
            }

            return match x.kind {
                DONE | ERROR => {
                    self.stream = Stream::Idle;

                    x.status()?;

                    match interrupted {
                        true => Err(Error::Interrupted),
                        false => Ok(None),
                    }
                }
                kind if kind != family => Err(Error::Unexpected { kind }),
                _ if interrupted => Err(Error::Interrupted),
                _ => x.attributes().map(Some),
            };
        }
    }

    fn slice(&self, x: Range<usize>) -> Result<&[u8], Error> {
        let have = self.recv.len();

        self.recv.get(x.clone()).ok_or(Error::Truncated {
            set: "netlink message",
            need: x.end,
            have,
        })
    }
}

fn acked(
    datagram: &[u8],
    seq: u32,
    family: u16,
    reply: &mut Option<Range<usize>>,
) -> Result<bool, Error> {
    let mut at = 0;

    while let Some(x) = frame(datagram, at) {
        let x = x?;

        at = x.next;

        if x.seq != seq {
            continue;
        }

        match x.kind {
            ERROR => return x.status().map(|()| true),
            kind if kind == family && reply.is_none() => *reply = Some(x.attributes()?),
            kind => return Err(Error::Unexpected { kind }),
        }
    }

    Ok(false)
}

/// The replies of a dump. A dump that the caller leaves is read to its end
/// before the next request.
pub struct Replies<'c, T, R> {
    client: &'c mut Client<T>,
    request: PhantomData<fn() -> R>,
}

impl<T: Transport, R: Dump> Replies<'_, T, R> {
    /// The next reply, or `None` at the end of the dump.
    pub async fn next(&mut self) -> Result<Option<R::Reply<'_>>, Error> {
        match self.client.record().await? {
            None => Ok(None),
            Some(x) => R::Reply::decode(self.client.slice(x)?).map(Some),
        }
    }
}
