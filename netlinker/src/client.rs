use crate::{
    Decode, Do, Dump, Encode, Error, Family, Request,
    wire::{
        ACK, CTRL, CTRL_GET_FAMILY, CTRL_VERSION, Command, DONE, DUMP, DUMP_INTR, ERROR, FamilyId,
        Lookup, REQUEST, frame, request,
    },
};
use std::{collections::BTreeMap, marker::PhantomData, ops::Range};

pub trait Transport {
    fn send(&mut self, datagram: &[u8]) -> impl Future<Output = Result<(), Error>> + Send;

    fn recv(&mut self, buf: &mut Vec<u8>) -> impl Future<Output = Result<(), Error>> + Send;
}

enum Stream {
    Idle,
    Dump { seq: u32, family: u16, at: usize },
}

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

    pub async fn call<R: Do>(&mut self, request: &R) -> Result<R::Reply<'_>, Error> {
        let x = self.command::<R>(REQUEST | ACK).await?;

        match self.exchange(x, request).await? {
            None => R::Reply::decode(&[]),
            Some(x) => R::Reply::decode(self.slice(x)?),
        }
    }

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

pub struct Replies<'c, T, R> {
    client: &'c mut Client<T>,
    request: PhantomData<fn() -> R>,
}

impl<T: Transport, R: Dump> Replies<'_, T, R> {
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
        Client, Decode, Do, Dump, Encode, Error, Family, Replies, Request, Slot, Transport, put,
        put_str,
    };
    use std::collections::VecDeque;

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

    enum Toy {}

    impl Family for Toy {
        const NAME: &'static str = "toy";
        const VERSION: u8 = 1;
    }

    enum Drum {}

    impl Family for Drum {
        const NAME: &'static str = "drum";
        const VERSION: u8 = 3;
    }

    struct Ping;

    impl Encode for Ping {
        fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error> {
            put(buf, 1, &[7]).map_err(|e| e.at("ping", "id"))
        }
    }

    impl Request for Ping {
        type Family = Toy;
        type Reply<'a> = ();

        const COMMAND: u8 = 1;
    }

    impl Do for Ping {}

    struct Get;

    impl Encode for Get {
        fn encode(&self, _: &mut Vec<u8>) -> Result<(), Error> {
            Ok(())
        }
    }

    impl Request for Get {
        type Family = Toy;
        type Reply<'a> = Name<'a>;

        const COMMAND: u8 = 2;
    }

    impl Do for Get {}

    impl Dump for Get {}

    struct Beat;

    impl Encode for Beat {
        fn encode(&self, _: &mut Vec<u8>) -> Result<(), Error> {
            Ok(())
        }
    }

    impl Request for Beat {
        type Family = Drum;
        type Reply<'a> = ();

        const COMMAND: u8 = 4;
    }

    impl Do for Beat {}

    #[derive(Debug, PartialEq, Eq)]
    struct Name<'a>(&'a str);

    impl<'a> Decode<'a> for Name<'a> {
        fn decode(payload: &'a [u8]) -> Result<Self, Error> {
            let mut x = Slot::new("name", "name");

            for attr in crate::Attrs::new("name", payload) {
                x.put(attr?.str())?;
            }

            x.required().map(Name)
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

    async fn names(client: &mut Client<Wire>) -> Result<Vec<String>, Error> {
        let mut xs = client.dump(&Get).await?;
        let mut names = vec![];

        while let Some(x) = xs.next().await? {
            names.push(x.0.to_owned());
        }

        Ok(names)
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
    async fn the_request_carries_family_command_version_and_flags() {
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

        assert_eq!(
            client.transport.sent.get(1).map(|x| x.get(20..)),
            Some(Some(&[5, 0, 1, 0, 7, 0, 0, 0][..]))
        );
    }

    #[tokio::test]
    async fn the_lookup_asks_for_the_family_by_name_once() {
        let mut client = kernel([ack(2), ack(3)]);

        client.call(&Ping).await.unwrap();
        client.call(&Ping).await.unwrap();

        let mut name = vec![];

        put_str(&mut name, 2, "toy").unwrap();

        assert_eq!(client.transport.sent.len(), 3);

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

        let sent: Vec<_> = client.transport.sent.iter().map(|x| header(x).0).collect();

        assert_eq!(sent, [CTRL, TOY, CTRL, DRUM, TOY]);

        assert_eq!(
            client.transport.sent.get(3).map(|x| header(x).3),
            Some([4, 3])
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

    #[tokio::test]
    async fn a_kernel_error_carries_its_errno_and_its_text_when_it_came() {
        let cases = [
            (0, None, None),
            (ACK_TLVS, Some("no such zone"), Some("no such zone")),
            (
                ACK_TLVS | CAPPED,
                Some("no such zone"),
                Some("no such zone"),
            ),
            (CAPPED, Some("no such zone"), None),
            (ACK_TLVS, None, None),
        ];

        for (flags, text, message) in cases {
            let mut client = kernel([error(2, EINVAL, flags, text)]);

            assert_eq!(
                client.call(&Ping).await,
                Err(Error::Kernel {
                    errno: EINVAL,
                    message: message.map(str::to_owned),
                }),
                "flags {flags:#x}"
            );
        }
    }

    #[tokio::test]
    async fn a_dump_reads_its_records_over_three_datagrams() {
        let mut client = kernel([
            [record(2, "a"), record(2, "b")].concat(),
            record(2, "c"),
            [record(2, "d"), done(2, 0, 0, None)].concat(),
        ]);

        let mut xs = client.dump(&Get).await.unwrap();
        let mut names = vec![];

        while let Some(x) = xs.next().await.unwrap() {
            names.push(x.0.to_owned());
        }

        assert_eq!(names, ["a", "b", "c", "d"]);
        assert_eq!(xs.next().await, Ok(None));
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
        let mut client = kernel([error(2, EINVAL, 0, None), ack(3)]);

        assert_eq!(
            names(&mut client).await,
            Err(Error::Kernel {
                errno: EINVAL,
                message: None,
            })
        );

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

        let mut xs = client.dump(&Get).await.unwrap();

        assert_eq!(xs.next().await, Ok(Some(Name("a"))));
        assert_eq!(xs.next().await, Err(Error::Interrupted));
        assert_eq!(xs.next().await, Ok(Some(Name("c"))));
        assert_eq!(xs.next().await, Err(Error::Interrupted));
        assert_eq!(xs.next().await, Ok(None));
    }

    #[tokio::test]
    async fn a_left_dump_is_drained_before_the_next_request() {
        let mut client = kernel([
            [record(2, "a"), record(2, "b")].concat(),
            [record(2, "c"), record_flags(2, "d", DUMP_INTR)].concat(),
            done(2, -EINVAL, 0, None),
            ack(3),
        ]);

        let mut xs = client.dump(&Get).await.unwrap();

        assert_eq!(xs.next().await, Ok(Some(Name("a"))));
        assert_eq!(client.call(&Ping).await, Ok(()));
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

    #[tokio::test]
    async fn a_malformed_answer_to_a_do_is_an_error() {
        let mut short_len = record(2, "a");

        if let Some(x) = short_len.first_mut() {
            *x = 8;
        }

        let cases = [
            (
                record(2, "a").get(..20).unwrap().to_vec(),
                truncated("netlink message", 28, 20),
            ),
            (short_len, truncated("netlink message", 16, 8)),
            (
                [&record(2, "a")[..], &[1, 2, 3]].concat(),
                truncated("netlink message", 16, 3),
            ),
            (
                message(TOY, 0, 2, &[1, 1]),
                truncated("generic netlink message", 4, 2),
            ),
            (
                message(ERROR, 0, 2, &[0, 0]),
                truncated("kernel status", 4, 2),
            ),
            (
                message(ERROR, ACK_TLVS, 2, &(-EINVAL).to_ne_bytes()),
                truncated("kernel status", 20, 4),
            ),
            (
                message(
                    ERROR,
                    ACK_TLVS,
                    2,
                    &[&(-EINVAL).to_ne_bytes()[..], &[0; 4]].concat(),
                ),
                truncated("kernel status", 20, 8),
            ),
            (
                message(DONE, 0, 2, &0_i32.to_ne_bytes()),
                Error::Unexpected { kind: DONE },
            ),
        ];

        for (datagram, e) in cases {
            let mut client = kernel([datagram]);

            assert_eq!(client.call(&Get).await, Err(e));
        }
    }

    #[tokio::test]
    async fn a_malformed_part_of_a_dump_is_an_error_at_that_part() {
        let mut short_len = record(2, "x");

        if let Some(x) = short_len.first_mut() {
            *x = 8;
        }

        let mut client = kernel([
            [message(TOY, 0, 2, &[1]), record(2, "a")].concat(),
            [message(0x30, 0, 2, &[]), record(2, "b")].concat(),
            [short_len, record(2, "lost")].concat(),
            [message(TOY, 0, 2, &[1, 1, 0, 0, 1, 0]), done(2, 0, 0, None)].concat(),
        ]);

        let mut xs = client.dump(&Get).await.unwrap();

        assert_eq!(
            xs.next().await,
            Err(truncated("generic netlink message", 4, 1))
        );

        assert_eq!(xs.next().await, Ok(Some(Name("a"))));
        assert_eq!(xs.next().await, Err(Error::Unexpected { kind: 0x30 }));
        assert_eq!(xs.next().await, Ok(Some(Name("b"))));
        assert_eq!(xs.next().await, Err(truncated("netlink message", 16, 8)));
        assert_eq!(xs.next().await, Err(truncated("name", 4, 2)));
        assert_eq!(xs.next().await, Ok(None));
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
