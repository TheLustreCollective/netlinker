use crate::{
    Decode, Do, Dump, Encode, Error, Family, Request,
    wire::{
        ACK, CTRL, CTRL_GET_FAMILY, CTRL_VERSION, Command, DONE, DUMP, DUMP_INTR, ERROR, FamilyId,
        Lookup, Message, Part, REQUEST, frame, request,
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

    /// As [`Transport::recv`] when a datagram is queued now, and gives true;
    /// gives false, with no wait, when none is. The client reads the answer
    /// of a `do` with it: the kernel queues that answer before the send
    /// returns.
    ///
    /// The default awaits [`Transport::recv`], which is right for a transport
    /// whose `recv` never waits for a datagram that is not queued.
    fn try_recv(&mut self, buf: &mut Vec<u8>) -> impl Future<Output = Result<bool, Error>> + Send {
        let x = self.recv(buf);

        async move { x.await.map(|()| true) }
    }
}

enum Stream {
    Idle,
    Open {
        seq: u32,
        family: u16,
        events: &'static [u8],
        at: At,
    },
}

#[derive(Clone, Copy)]
enum At {
    Unread(usize),
    Reported(usize),
}

impl At {
    const fn offset(self) -> usize {
        match self {
            Self::Unread(x) | Self::Reported(x) => x,
        }
    }

    const fn report(&mut self, interrupted: bool) -> Result<(), Error> {
        match (*self, interrupted) {
            (Self::Unread(x), true) => {
                *self = Self::Reported(x);

                Err(Error::Interrupted)
            }
            (Self::Unread(_), false) | (Self::Reported(_), _) => Ok(()),
        }
    }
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

    /// Sends a `do` request and gives its reply.
    ///
    /// The request asks for an ACK when [`Do::ACK`] is true, and the ACK ends
    /// the call; otherwise the reply, or an error message, ends it. The reads
    /// after the send do not wait: the kernel runs the handler inside the
    /// send, so a `do` with nothing queued after it is [`Error::NoReply`].
    ///
    /// It can return an error of a dump that the caller left, as [`Client::dump`] says.
    pub async fn call<R: Do>(&mut self, request: &R) -> Result<R::Reply<'_>, Error> {
        let flags = match R::ACK {
            true => REQUEST | ACK,
            false => REQUEST,
        };

        let x = self.command::<R>(flags).await?;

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

        self.open(x, request, <R::Family as Family>::EVENTS).await?;

        Ok(Replies {
            client: self,
            request: PhantomData,
        })
    }

    /// Sends one request exactly as `request` gives it and gives a cursor over
    /// each message that answers it, with no decoding.
    ///
    /// The flags of the request are sent as they are: [`RawRequest::call`]
    /// and [`RawRequest::dump`] set them as [`Client::call`] and
    /// [`Client::dump`] do, or set the field yourself. The client sets the
    /// length, the sequence number and the port. The attribute bytes go out
    /// unchanged, also when they are not valid attributes.
    ///
    /// The cursor gives each message of the family, also one with an event
    /// command, then [`RawReply::Ack`] or [`RawReply::Done`] at the end, as
    /// [`RawReplies::next`] says. A request with neither `ACK` nor `DUMP` that
    /// the kernel accepts gets no message that marks the end: after its
    /// replies, `next` waits for a datagram that does not come, and so does a
    /// drain before the next request. Put a time limit on such a request and
    /// drop the client after it.
    ///
    /// It can return an error of a dump that the caller left, as [`Client::dump`] says.
    ///
    /// ```no_run
    /// use netlinker::{Client, Error, RawReply, RawRequest, Transport};
    ///
    /// async fn probe<T: Transport>(client: &mut Client<T>) -> Result<(), Error> {
    ///     let family = client.family_id("gadget").await?;
    ///
    ///     let request = RawRequest::call(family, 4, 2, &[5, 0, 1, 0, 7, 0, 0, 0]);
    ///
    ///     let mut replies = client.raw(&request).await?;
    ///
    ///     while let Some(x) = replies.next().await? {
    ///         if let RawReply::Message {
    ///             command,
    ///             attributes,
    ///             ..
    ///         } = x
    ///         {
    ///             println!("{command}: {attributes:?}");
    ///         }
    ///     }
    ///
    ///     Ok(())
    /// }
    /// ```
    pub async fn raw(&mut self, request: &RawRequest<'_>) -> Result<RawReplies<'_, T>, Error> {
        let x = Command {
            family: request.family,
            command: request.command,
            version: request.version,
            flags: request.flags,
        };

        self.open(x, &Verbatim(request.attributes), &[]).await?;

        Ok(RawReplies { client: self })
    }

    async fn open(
        &mut self,
        x: Command,
        payload: &impl Encode,
        events: &'static [u8],
    ) -> Result<(), Error> {
        let seq = self.send(x, payload).await?;

        self.recv.clear();

        self.stream = Stream::Open {
            seq,
            family: x.family,
            events,
            at: At::Unread(0),
        };

        Ok(())
    }

    async fn command<R: Request>(&mut self, flags: u16) -> Result<Command, Error> {
        Ok(Command {
            family: self.family_id(<R::Family as Family>::NAME).await?,
            command: R::COMMAND,
            version: <R::Family as Family>::VERSION,
            flags,
        })
    }

    /// The id of the family `name`, looked up one time and then kept.
    ///
    /// A family that the kernel does not have gives [`Error::NoFamily`]; the
    /// client does not keep that answer, so a later request looks the family
    /// up again.
    ///
    /// ```no_run
    /// use netlinker::{Client, Error, Transport};
    ///
    /// async fn id<T: Transport>(client: &mut Client<T>) -> Result<u16, Error> {
    ///     client.family_id("nlctrl").await
    /// }
    /// ```
    pub async fn family_id(&mut self, name: &'static str) -> Result<u16, Error> {
        if let Some(x) = self.families.get(name) {
            return Ok(*x);
        }

        let lookup = Command {
            family: CTRL,
            command: CTRL_GET_FAMILY,
            version: CTRL_VERSION,
            flags: REQUEST,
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
        let ack = x.flags & ACK != 0;
        let mut reply = None;

        loop {
            let buf = match reply {
                None => &mut self.recv,
                Some(_) => &mut self.ack,
            };

            if !self.transport.try_recv(buf).await? {
                return Err(Error::NoReply);
            }

            if answered(buf, seq, x.family, ack, &mut reply)? {
                return Ok(reply);
            }
        }
    }

    async fn drain(&mut self) -> Result<(), Error> {
        while let Stream::Open { .. } = self.stream {
            match self.step().await {
                Ok(_) | Err(Error::Interrupted | Error::Kernel { .. }) => {}
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }

    async fn step(&mut self) -> Result<Option<Step>, Error> {
        loop {
            let Stream::Open {
                seq,
                family,
                events,
                ref mut at,
            } = self.stream
            else {
                return Ok(None);
            };

            let Some(x) = frame(&self.recv, at.offset()) else {
                self.transport.recv(&mut self.recv).await?;

                *at = At::Unread(0);

                continue;
            };

            at.report(
                x.as_ref()
                    .is_ok_and(|x| x.seq == seq && x.flags & DUMP_INTR != 0),
            )?;

            *at = At::Unread(x.as_ref().map_or(self.recv.len(), |x| x.next));

            let x = x?;

            if x.seq != seq {
                continue;
            }

            let part = match x.kind {
                kind @ (DONE | ERROR) => {
                    self.stream = Stream::Idle;

                    x.status()?;

                    return Ok(Some(match kind {
                        DONE => Step::Done,
                        _ => Step::Ack,
                    }));
                }
                kind if kind != family => return Err(Error::Unexpected { kind }),
                _ => x.part(events)?,
            };

            match part {
                Part::Record(x) => return Ok(Some(Step::Message(x))),
                Part::Event => {}
            }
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

fn answered(
    datagram: &[u8],
    seq: u32,
    family: u16,
    ack: bool,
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
            kind if kind == family && reply.is_none() => {
                *reply = Some(x.message()?.attributes);

                if !ack {
                    return Ok(true);
                }
            }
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
        match self.client.step().await? {
            None | Some(Step::Ack | Step::Done) => Ok(None),
            Some(Step::Message(x)) => R::Reply::decode(self.client.slice(x.attributes)?).map(Some),
        }
    }
}

enum Step {
    Message(Message),
    Ack,
    Done,
}

struct Verbatim<'a>(&'a [u8]);

impl Encode for Verbatim<'_> {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error> {
        buf.extend_from_slice(self.0);

        Ok(())
    }
}

/// One generic netlink request that [`Client::raw`] sends as it is.
///
/// ```no_run
/// use netlinker::RawRequest;
///
/// let dump = RawRequest::dump(0x10, 3, 2, &[]);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawRequest<'a> {
    /// The family id, for example from [`Client::family_id`].
    pub family: u16,
    /// The generic netlink command.
    pub command: u8,
    /// The generic netlink version.
    pub version: u8,
    /// The netlink flags, sent as they are.
    pub flags: u16,
    /// The attribute bytes after the generic netlink header, sent as they are.
    pub attributes: &'a [u8],
}

impl<'a> RawRequest<'a> {
    /// A `do` request that asks for an acknowledgement, with the flags of
    /// [`Client::call`] for a [`Do`] whose `ACK` is true.
    #[must_use]
    pub const fn call(family: u16, command: u8, version: u8, attributes: &'a [u8]) -> Self {
        Self {
            family,
            command,
            version,
            flags: REQUEST | ACK,
            attributes,
        }
    }

    /// A dump request, with the flags of [`Client::dump`].
    #[must_use]
    pub const fn dump(family: u16, command: u8, version: u8, attributes: &'a [u8]) -> Self {
        Self {
            family,
            command,
            version,
            flags: REQUEST | DUMP,
            attributes,
        }
    }
}

/// One step of the answer to a [`RawRequest`].
///
/// ```no_run
/// use netlinker::RawReply;
///
/// fn ended(x: &RawReply<'_>) -> bool {
///     matches!(x, RawReply::Ack | RawReply::Done)
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawReply<'a> {
    /// A message of the family, not decoded. `attributes` borrows from the
    /// receive buffer of the client until the next step.
    Message {
        command: u8,
        version: u8,
        attributes: &'a [u8],
    },
    /// An error message with status 0: the kernel acknowledged the request.
    /// It is the last step.
    Ack,
    /// The end of a dump with status 0. It is the last step.
    Done,
}

/// The answer to a [`RawRequest`], one message at a time. An answer that the
/// caller leaves is read to its end before the next request.
pub struct RawReplies<'c, T> {
    client: &'c mut Client<T>,
}

impl<T: Transport> RawReplies<'_, T> {
    /// The next step of the answer, or `None` after its end.
    ///
    /// A step that needs a new datagram awaits one receive of the transport, so
    /// a time limit on one call to `next` limits the wait for one datagram.
    ///
    /// ```no_run
    /// use netlinker::{Error, RawReplies, RawReply, Transport};
    ///
    /// async fn count<T: Transport>(replies: &mut RawReplies<'_, T>) -> Result<usize, Error> {
    ///     let mut n = 0;
    ///
    ///     while let Some(RawReply::Message { .. }) = replies.next().await? {
    ///         n += 1;
    ///     }
    ///
    ///     Ok(n)
    /// }
    /// ```
    pub async fn next(&mut self) -> Result<Option<RawReply<'_>>, Error> {
        Ok(match self.client.step().await? {
            None => None,
            Some(Step::Ack) => Some(RawReply::Ack),
            Some(Step::Done) => Some(RawReply::Done),
            Some(Step::Message(x)) => Some(RawReply::Message {
                command: x.command,
                version: x.version,
                attributes: self.client.slice(x.attributes)?,
            }),
        })
    }

    /// A request with neither `ACK` nor `DUMP` gets no end mark, so a drain
    /// would wait forever; `end` skips the drain. Unread steps are lost, and
    /// so is a kernel error among them.
    pub fn end(self) {
        self.client.stream = Stream::Idle;
    }
}
