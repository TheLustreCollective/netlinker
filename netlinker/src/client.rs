use crate::{
    Decode, Do, Dump, Encode, Error, Family, Request,
    wire::{
        ACK, CTRL, CTRL_GET_FAMILY, CTRL_VERSION, Command, DONE, DUMP, DUMP_INTR, ERROR, FamilyId,
        Lookup, REQUEST, frame, request,
    },
};
use std::{collections::BTreeMap, marker::PhantomData, ops::Range};

/// Sends and receives whole netlink datagrams: a socket, or [`Replay`](crate::Replay) in tests.
pub trait Transport {
    /// Sends one datagram that holds one request.
    fn send(&mut self, datagram: &[u8]) -> impl Future<Output = Result<(), Error>> + Send;

    /// Replaces the contents of `buf` with the next datagram.
    fn recv(&mut self, buf: &mut Vec<u8>) -> impl Future<Output = Result<(), Error>> + Send;
}

enum Stream {
    Idle,
    Dump { seq: u32, family: u16, at: usize },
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

    /// The transport, for example to read the requests that a [`Replay`](crate::Replay) kept.
    pub const fn transport(&self) -> &T {
        &self.transport
    }

    /// Sends a `do` request with the ack flag and gives its reply after the ack.
    pub async fn call<R: Do>(&mut self, request: &R) -> Result<R::Reply<'_>, Error> {
        let x = self.command::<R>(REQUEST | ACK).await?;

        match self.exchange(x, request).await? {
            None => R::Reply::decode(&[]),
            Some(x) => R::Reply::decode(self.slice(x)?),
        }
    }

    /// Sends a `dump` request and gives a cursor over its replies.
    pub async fn dump<R: Dump>(&mut self, request: &R) -> Result<Replies<'_, T, R>, Error> {
        let x = self.command::<R>(REQUEST | DUMP).await?;
        let seq = self.send(x, request).await?;

        self.recv.clear();

        self.stream = Stream::Dump {
            seq,
            family: x.family,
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

        let FamilyId(id) = match self.exchange(lookup, &Lookup(name)).await? {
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
            let Stream::Dump { seq, family, at } = self.stream else {
                return Ok(None);
            };

            let Some(x) = frame(&self.recv, at) else {
                self.transport.recv(&mut self.recv).await?;

                self.stream = Stream::Dump { seq, family, at: 0 };

                continue;
            };

            let next = x.as_ref().map_or(self.recv.len(), |x| x.next);

            self.stream = Stream::Dump {
                seq,
                family,
                at: next,
            };

            let x = x?;

            if x.seq != seq {
                continue;
            }

            let interrupted = x.flags & DUMP_INTR != 0;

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

#[cfg(test)]
mod tests {
    use crate::{
        Client, Error, Replies, Transport, put, put_str,
        toy::{Beat, Get, Name, Ping, names, step, steps},
    };
    use std::collections::VecDeque;
    use test_case::test_case;

    const TOY: u16 = 0x20;
    const DRUM: u16 = 0x21;
    const CTRL: u16 = 0x10;
    const ERROR: u16 = 2;
    const DONE: u16 = 3;
    const REQUEST: u16 = 0x1;
    const ACK: u16 = 0x4;
    const DUMP_INTR: u16 = 0x10;
    const DUMP: u16 = 0x300;
    const CAPPED: u16 = 0x100;
    const ACK_TLVS: u16 = 0x200;
    const ENOENT: i32 = 2;
    const EINVAL: i32 = 22;

    #[derive(Default)]
    struct Wire {
        incoming: VecDeque<Vec<u8>>,
        sent: Vec<Vec<u8>>,
    }

    impl Transport for Wire {
        async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
            self.sent.push(datagram.to_vec());

            Ok(())
        }

        async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
            let x = self
                .incoming
                .pop_front()
                .ok_or(std::io::Error::from(std::io::ErrorKind::UnexpectedEof))?;

            buf.clear();
            buf.extend_from_slice(&x);

            Ok(())
        }
    }

    fn message(kind: u16, flags: u16, seq: u32, body: &[u8]) -> Vec<u8> {
        let len = u32::try_from(16 + body.len()).unwrap();

        let mut x = [
            &len.to_ne_bytes()[..],
            &kind.to_ne_bytes(),
            &flags.to_ne_bytes(),
            &seq.to_ne_bytes(),
            &[0; 4],
            body,
        ]
        .concat();

        x.resize(x.len().next_multiple_of(4), 0);

        x
    }

    fn generic(kind: u16, flags: u16, seq: u32, attrs: &[u8]) -> Vec<u8> {
        message(kind, flags, seq, &[&[1, 1, 0, 0], attrs].concat())
    }

    fn record(seq: u32, name: &str) -> Vec<u8> {
        record_flags(seq, name, 0)
    }

    fn record_flags(seq: u32, name: &str, flags: u16) -> Vec<u8> {
        let mut attrs = vec![];

        put_str(&mut attrs, 1, name).unwrap();

        generic(TOY, flags, seq, &attrs)
    }

    fn lookup(seq: u32, id: u16) -> Vec<u8> {
        let mut attrs = vec![];

        put_str(&mut attrs, 2, "toy").unwrap();
        put(&mut attrs, 1, &id.to_ne_bytes()).unwrap();

        [generic(CTRL, 0, seq, &attrs), ack(seq)].concat()
    }

    fn ack(seq: u32) -> Vec<u8> {
        let request = message(TOY, REQUEST | ACK, seq, &[]);

        message(
            ERROR,
            CAPPED,
            seq,
            &[&0_i32.to_ne_bytes()[..], &request].concat(),
        )
    }

    fn ext_ack(text: &str) -> Vec<u8> {
        let mut x = vec![];

        put(&mut x, 2, &[0; 4]).unwrap();
        put_str(&mut x, 1, text).unwrap();

        x
    }

    fn error(seq: u32, errno: i32, flags: u16, text: Option<&str>) -> Vec<u8> {
        let request = generic(TOY, REQUEST | ACK, seq, &[8, 0, 1, 0, 7, 0, 0, 0]);

        let request = match flags & CAPPED {
            0 => &request,
            _ => request.get(..16).unwrap(),
        };

        let tlvs = text.map(ext_ack).unwrap_or_default();

        message(
            ERROR,
            flags,
            seq,
            &[&(-errno).to_ne_bytes()[..], request, &tlvs].concat(),
        )
    }

    fn done(seq: u32, status: i32, flags: u16, text: Option<&str>) -> Vec<u8> {
        let tlvs = text.map(ext_ack).unwrap_or_default();

        message(
            DONE,
            flags,
            seq,
            &[&status.to_ne_bytes()[..], &tlvs].concat(),
        )
    }

    fn kernel(xs: impl IntoIterator<Item = Vec<u8>>) -> Client<Wire> {
        Client::new(Wire {
            incoming: [lookup(1, TOY)].into_iter().chain(xs).collect(),
            sent: vec![],
        })
    }

    fn header(datagram: &[u8]) -> (u16, u16, u32, [u8; 2]) {
        let x = |at: usize| datagram.get(at).copied().unwrap();

        (
            u16::from_ne_bytes([x(4), x(5)]),
            u16::from_ne_bytes([x(6), x(7)]),
            u32::from_ne_bytes([x(8), x(9), x(10), x(11)]),
            [x(16), x(17)],
        )
    }

    #[tokio::test]
    async fn an_ack_alone_answers_a_request_with_no_reply() {
        let mut client = kernel([ack(2)]);

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn an_ack_alone_is_a_missing_field_for_a_typed_reply() {
        let mut client = kernel([ack(2)]);

        assert_eq!(
            client.call(&Get).await,
            Err(Error::Missing {
                set: "name",
                attr: "name",
            })
        );
    }

    #[tokio::test]
    async fn a_reply_and_its_ack_share_one_datagram() {
        let mut client = kernel([[record(2, "a"), ack(2)].concat()]);

        assert_eq!(client.call(&Get).await, Ok(Name("a")));
    }

    #[tokio::test]
    async fn an_ack_in_a_later_datagram_keeps_the_reply() {
        let mut client = kernel([record(2, "a"), ack(2)]);

        assert_eq!(client.call(&Get).await, Ok(Name("a")));
    }

    #[tokio::test]
    async fn a_second_reply_to_a_do_is_unexpected() {
        let mut client = kernel([record(2, "a"), record(2, "b")]);

        assert_eq!(
            client.call(&Get).await,
            Err(Error::Unexpected { kind: TOY })
        );
    }

    #[tokio::test]
    async fn a_message_with_another_sequence_number_is_skipped() {
        let mut client = kernel([[record(1, "old"), ack(1), record(2, "a")].concat(), ack(2)]);

        assert_eq!(client.call(&Get).await, Ok(Name("a")));
    }

    #[tokio::test]
    async fn each_request_carries_family_flags_sequence_command_and_version() {
        let mut client = kernel([ack(2), done(3, 0, 0, None)]);

        client.call(&Ping).await.unwrap();
        names(&mut client).await.unwrap();

        let sent: Vec<_> = client.transport.sent.iter().map(|x| header(x)).collect();

        assert_eq!(
            sent,
            [
                (CTRL, REQUEST | ACK, 1, [3, 2]),
                (TOY, REQUEST | ACK, 2, [1, 1]),
                (TOY, REQUEST | DUMP, 3, [2, 1]),
            ]
        );
    }

    #[tokio::test]
    async fn a_request_carries_its_payload_after_the_headers() {
        let mut client = kernel([ack(2)]);

        client.call(&Ping).await.unwrap();

        assert_eq!(
            client.transport.sent.get(1).map(|x| x.get(20..)),
            Some(Some(&[5, 0, 1, 0, 7, 0, 0, 0][..]))
        );
    }

    #[tokio::test]
    async fn the_lookup_runs_once_for_a_family() {
        let mut client = kernel([ack(2), ack(3)]);

        client.call(&Ping).await.unwrap();
        client.call(&Ping).await.unwrap();

        let sent: Vec<_> = client.transport.sent.iter().map(|x| header(x).0).collect();

        assert_eq!(sent, [CTRL, TOY, TOY]);
    }

    #[tokio::test]
    async fn the_lookup_asks_for_the_family_by_its_name() {
        let mut client = kernel([ack(2)]);
        let mut name = vec![];

        client.call(&Ping).await.unwrap();
        put_str(&mut name, 2, "toy").unwrap();

        assert_eq!(
            client.transport.sent.first().map(|x| x.get(20..)),
            Some(Some(&name[..]))
        );
    }

    #[tokio::test]
    async fn two_families_share_one_client() {
        let mut client = kernel([ack(2), lookup(3, DRUM), ack(4), ack(5)]);

        client.call(&Ping).await.unwrap();
        client.call(&Beat).await.unwrap();
        client.call(&Ping).await.unwrap();

        let sent: Vec<_> = client
            .transport
            .sent
            .iter()
            .map(|x| {
                let (family, _, _, command) = header(x);

                (family, command)
            })
            .collect();

        assert_eq!(
            sent,
            [
                (CTRL, [3, 2]),
                (TOY, [1, 1]),
                (CTRL, [3, 2]),
                (DRUM, [4, 3]),
                (TOY, [1, 1]),
            ]
        );
    }

    #[tokio::test]
    async fn a_family_that_the_kernel_does_not_have_is_its_error() {
        let mut client = Client::new(Wire {
            incoming: [error(1, ENOENT, 0, None)].into(),
            sent: vec![],
        });

        assert_eq!(
            client.call(&Ping).await,
            Err(Error::Kernel {
                errno: ENOENT,
                message: None,
            })
        );
    }

    #[test_case(0, None, None ; "a bare status")]
    #[test_case(ACK_TLVS, Some("no such zone"), Some("no such zone") ; "a text after the whole request")]
    #[test_case(ACK_TLVS | CAPPED, Some("no such zone"), Some("no such zone") ; "a text after a capped request")]
    #[test_case(CAPPED, Some("no such zone"), None ; "a text with no flag for it")]
    #[test_case(ACK_TLVS, None, None ; "a flag with no text")]
    #[tokio::test]
    async fn a_kernel_error_carries_its_errno_and_its_text_when_it_came(
        flags: u16,
        text: Option<&str>,
        message: Option<&str>,
    ) {
        let mut client = kernel([error(2, EINVAL, flags, text)]);

        assert_eq!(
            client.call(&Ping).await,
            Err(Error::Kernel {
                errno: EINVAL,
                message: message.map(str::to_owned),
            })
        );
    }

    #[tokio::test]
    async fn a_dump_reads_its_records_over_three_datagrams() {
        let mut client = kernel([
            [record(2, "a"), record(2, "b")].concat(),
            record(2, "c"),
            [record(2, "d"), done(2, 0, 0, None)].concat(),
        ]);

        assert_eq!(
            steps(&mut client, 6).await,
            Ok(vec![
                step("a"),
                step("b"),
                step("c"),
                step("d"),
                Ok(None),
                Ok(None)
            ])
        );
    }

    #[tokio::test]
    async fn a_dump_that_ends_with_a_negative_status_is_a_kernel_error() {
        let mut client = kernel([[
            record(2, "a"),
            done(2, -EINVAL, ACK_TLVS, Some("bad filter")),
        ]
        .concat()]);

        assert_eq!(
            names(&mut client).await,
            Err(Error::Kernel {
                errno: EINVAL,
                message: Some("bad filter".to_owned()),
            })
        );
    }

    #[tokio::test]
    async fn an_error_message_ends_a_dump() {
        let mut client = kernel([error(2, EINVAL, 0, None)]);

        assert_eq!(
            names(&mut client).await,
            Err(Error::Kernel {
                errno: EINVAL,
                message: None,
            })
        );
    }

    #[tokio::test]
    async fn a_request_after_an_error_message_needs_no_drain() {
        let mut client = kernel([error(2, EINVAL, 0, None), ack(3)]);

        _ = names(&mut client).await;

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn the_interrupted_flag_is_an_error_at_its_message() {
        let mut client = kernel([
            [
                record(2, "a"),
                record_flags(2, "b", DUMP_INTR),
                record(2, "c"),
            ]
            .concat(),
            done(2, 0, DUMP_INTR, None),
        ]);

        assert_eq!(
            steps(&mut client, 5).await,
            Ok(vec![
                step("a"),
                Err(Error::Interrupted),
                step("c"),
                Err(Error::Interrupted),
                Ok(None)
            ])
        );
    }

    fn left() -> Client<Wire> {
        kernel([
            [record(2, "a"), record(2, "b")].concat(),
            [record(2, "c"), record_flags(2, "d", DUMP_INTR)].concat(),
            done(2, -EINVAL, 0, None),
            ack(3),
        ])
    }

    #[tokio::test]
    async fn a_left_dump_is_drained_before_the_next_request() {
        let mut client = left();

        client.dump(&Get).await.unwrap().next().await.unwrap();

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn a_drain_reads_each_datagram_of_the_left_dump() {
        let mut client = left();

        client.dump(&Get).await.unwrap().next().await.unwrap();
        client.call(&Ping).await.unwrap();

        assert!(client.transport.incoming.is_empty());
    }

    #[tokio::test]
    async fn a_dump_that_ended_in_the_last_datagram_needs_no_drain() {
        let mut client = kernel([[record(2, "a"), done(2, 0, 0, None)].concat(), ack(3)]);

        client.dump(&Get).await.unwrap().next().await.unwrap();

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn a_dump_left_before_its_first_record_is_drained() {
        let mut client = kernel([done(2, 0, 0, None), ack(3)]);

        client.dump(&Get).await.unwrap();

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn a_transport_error_in_a_drain_reaches_the_caller() {
        let mut client = kernel([]);

        client.dump(&Get).await.unwrap();

        assert!(matches!(
            client.call(&Ping).await,
            Err(Error::Transport { .. })
        ));
    }

    fn truncated(set: &'static str, need: usize, have: usize) -> Error {
        Error::Truncated { set, need, have }
    }

    fn short_len() -> Vec<u8> {
        let mut x = record(2, "a");

        if let Some(x) = x.first_mut() {
            *x = 8;
        }

        x
    }

    fn header_only() -> Vec<u8> {
        record(2, "a").get(..20).unwrap().to_vec()
    }

    #[test_case(header_only(), truncated("netlink message", 28, 20) ; "a length past the end")]
    #[test_case(short_len(), truncated("netlink message", 16, 8) ; "a length shorter than the header")]
    #[test_case([&record(2, "a")[..], &[1, 2, 3]].concat(), truncated("netlink message", 16, 3) ; "a tail shorter than a header")]
    #[test_case(message(TOY, 0, 2, &[1, 1]), truncated("generic netlink message", 4, 2) ; "a short generic header")]
    #[test_case(message(ERROR, 0, 2, &[0, 0]), truncated("kernel status", 4, 2) ; "a short status")]
    #[test_case(message(ERROR, ACK_TLVS, 2, &(-EINVAL).to_ne_bytes()), truncated("kernel status", 20, 4) ; "attributes with no request header")]
    #[test_case(message(ERROR, ACK_TLVS, 2, &[&(-EINVAL).to_ne_bytes()[..], &[0; 4]].concat()), truncated("kernel status", 20, 8) ; "attributes with a short request header")]
    #[test_case(message(ERROR, ACK_TLVS, 2, &[&(-EINVAL).to_ne_bytes()[..], &u32::MAX.to_ne_bytes(), &[0; 12]].concat()), truncated("kernel status", usize::try_from(u32::MAX).unwrap().saturating_add(4), 20) ; "attributes after a request length past the end")]
    #[test_case(message(DONE, 0, 2, &0_i32.to_ne_bytes()), Error::Unexpected { kind: DONE } ; "the end of a dump")]
    #[tokio::test]
    async fn a_malformed_answer_to_a_do_is_an_error(datagram: Vec<u8>, e: Error) {
        let mut client = kernel([datagram]);

        assert_eq!(client.call(&Get).await, Err(e));
    }

    #[tokio::test]
    async fn a_malformed_part_of_a_dump_is_an_error_at_that_part() {
        let mut client = kernel([
            [message(TOY, 0, 2, &[1]), record(2, "a")].concat(),
            [message(0x30, 0, 2, &[]), record(2, "b")].concat(),
            [short_len(), record(2, "lost")].concat(),
            [message(TOY, 0, 2, &[1, 1, 0, 0, 1, 0]), done(2, 0, 0, None)].concat(),
        ]);

        assert_eq!(
            steps(&mut client, 7).await,
            Ok(vec![
                Err(truncated("generic netlink message", 4, 1)),
                step("a"),
                Err(Error::Unexpected { kind: 0x30 }),
                step("b"),
                Err(truncated("netlink message", 16, 8)),
                Err(truncated("name", 4, 2)),
                Ok(None)
            ])
        );
    }

    #[tokio::test]
    async fn a_malformed_header_in_a_drain_reaches_the_caller() {
        let mut client = kernel([[record(2, "a"), vec![1, 2, 3]].concat()]);

        client.dump(&Get).await.unwrap().next().await.unwrap();

        assert_eq!(
            client.call(&Ping).await,
            Err(truncated("netlink message", 16, 3))
        );
    }

    fn send<X: Send>(_: X) {}

    #[test]
    fn the_futures_of_call_and_next_are_send() {
        send(async {
            let mut client = Client::new(Wire::default());

            client.call(&Ping).await?;

            let mut xs: Replies<'_, Wire, Get> = client.dump(&Get).await?;

            xs.next().await.map(drop)
        });
    }
}
