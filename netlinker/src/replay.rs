use crate::{
    Encode, Error, Transport, put, put_str,
    wire::{
        ACK_TLVS, CAPPED, CTRL_FAMILY_ID, DONE, DUMP_INTR, ERROR, EXT_ACK_MSG, HEADER, MULTI, Open,
        frame,
    },
};
use std::collections::VecDeque;

enum Answer {
    Family(u16),
    Reply(Vec<u8>),
    Ack,
    Error { errno: i32, message: Option<String> },
    Dump { parts: Vec<Vec<Vec<u8>>>, done: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A request as a [`Replay`] received it.
pub struct Sent {
    /// The family id of the request, or the id of `nlctrl` for a lookup.
    pub family: u16,
    /// The netlink flags of the request.
    pub flags: u16,
    /// The generic netlink command.
    pub command: u8,
    /// The attributes after the headers.
    pub payload: Vec<u8>,
}

#[derive(Default)]
/// A [`Transport`] for tests that answers each request with the next answer of
/// its script and keeps the requests.
pub struct Replay {
    script: VecDeque<Answer>,
    datagrams: VecDeque<Vec<u8>>,
    requests: Vec<Sent>,
}

struct To {
    header: [u8; HEADER],
    kind: u16,
    seq: u32,
    command: u8,
    version: u8,
}

impl Replay {
    /// Answers a family lookup with `id`.
    pub fn family(&mut self, id: u16) -> &mut Self {
        self.script.push_back(Answer::Family(id));

        self
    }

    /// Answers a `do` request with the record `x`, then an ack.
    pub fn reply(&mut self, x: &impl Encode) -> Result<&mut Self, Error> {
        let mut payload = vec![];

        x.encode(&mut payload)?;

        self.script.push_back(Answer::Reply(payload));

        Ok(self)
    }

    /// Answers a request with an ack.
    pub fn ack(&mut self) -> &mut Self {
        self.script.push_back(Answer::Ack);

        self
    }

    /// Answers a request with a kernel error and, when given, its extended ack text.
    pub fn error(&mut self, errno: i32, message: Option<&str>) -> &mut Self {
        self.script.push_back(Answer::Error {
            errno,
            message: message.map(str::to_owned),
        });

        self
    }

    /// Answers a dump with one datagram for each part, then the end of the dump.
    pub fn dump<R: Encode>(&mut self, parts: &[&[R]]) -> Result<&mut Self, Error> {
        self.parts(parts, MULTI)
    }

    /// As [`Replay::dump`], with the interrupted flag on the end of the dump.
    pub fn interrupted<R: Encode>(&mut self, parts: &[&[R]]) -> Result<&mut Self, Error> {
        self.parts(parts, MULTI | DUMP_INTR)
    }

    fn parts<R: Encode>(&mut self, parts: &[&[R]], done: u16) -> Result<&mut Self, Error> {
        let parts = parts
            .iter()
            .map(|xs| {
                xs.iter()
                    .map(|x| {
                        let mut payload = vec![];

                        x.encode(&mut payload)?;

                        Ok(payload)
                    })
                    .collect()
            })
            .collect::<Result<_, Error>>()?;

        self.script.push_back(Answer::Dump { parts, done });

        Ok(self)
    }

    /// The requests that the replay received, in order.
    pub fn requests(&self) -> &[Sent] {
        &self.requests
    }

    fn answer(&mut self, x: Answer, to: &To) -> Result<(), Error> {
        match x {
            Answer::Family(id) => {
                let mut payload = vec![];

                put(&mut payload, CTRL_FAMILY_ID, &id.to_ne_bytes())
                    .map_err(|e| e.at("nlctrl family", "id"))?;

                self.datagram(|buf| data(buf, to, 0, &payload))?;

                self.datagram(|buf| status(buf, to, 0, None))
            }
            Answer::Reply(payload) => {
                self.datagram(|buf| data(buf, to, 0, &payload))?;

                self.datagram(|buf| status(buf, to, 0, None))
            }
            Answer::Ack => self.datagram(|buf| status(buf, to, 0, None)),
            Answer::Error { errno, message } => {
                self.datagram(|buf| status(buf, to, errno, message.as_deref()))
            }
            Answer::Dump { parts, done } => {
                for xs in parts {
                    self.datagram(|buf| xs.iter().try_for_each(|x| data(buf, to, MULTI, x)))?;
                }

                self.datagram(|buf| {
                    let x = Open::begin(buf, DONE, done, to.seq);

                    buf.extend_from_slice(&0_i32.to_ne_bytes());

                    x.end(buf)
                })
            }
        }
    }

    fn datagram(&mut self, f: impl FnOnce(&mut Vec<u8>) -> Result<(), Error>) -> Result<(), Error> {
        let mut buf = vec![];

        f(&mut buf)?;

        self.datagrams.push_back(buf);

        Ok(())
    }
}

fn data(buf: &mut Vec<u8>, to: &To, flags: u16, payload: &[u8]) -> Result<(), Error> {
    let x = Open::begin(buf, to.kind, flags, to.seq);

    buf.extend_from_slice(&[to.command, to.version, 0, 0]);
    buf.extend_from_slice(payload);

    x.end(buf)
}

fn status(buf: &mut Vec<u8>, to: &To, errno: i32, message: Option<&str>) -> Result<(), Error> {
    let flags = match message {
        None => CAPPED,
        Some(_) => CAPPED | ACK_TLVS,
    };

    let x = Open::begin(buf, ERROR, flags, to.seq);

    buf.extend_from_slice(&errno.saturating_neg().to_ne_bytes());
    buf.extend_from_slice(&to.header);

    if let Some(text) = message {
        put_str(buf, EXT_ACK_MSG, text).map_err(|e| e.at("extended ack", "msg"))?;
    }

    x.end(buf)
}

fn exhausted() -> Error {
    std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into()
}

impl Transport for Replay {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        let short = |need| Error::Truncated {
            set: "generic netlink request",
            need,
            have: datagram.len(),
        };

        let x = frame(datagram, 0).ok_or(short(HEADER))??;

        let (Some((header, _)), [command, version, _, _, payload @ ..]) =
            (datagram.split_first_chunk::<HEADER>(), x.body)
        else {
            return Err(short(HEADER + 4));
        };

        self.requests.push(Sent {
            family: x.kind,
            flags: x.flags,
            command: *command,
            payload: payload.to_vec(),
        });

        let to = To {
            header: *header,
            kind: x.kind,
            seq: x.seq,
            command: *command,
            version: *version,
        };

        let answer = self.script.pop_front().ok_or_else(exhausted)?;

        self.answer(answer, &to)
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        let x = self.datagrams.pop_front().ok_or_else(exhausted)?;

        buf.clear();
        buf.extend_from_slice(&x);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Client, Error, Replay, Sent, Transport as _, put, put_str,
        toy::{Get, Name, Ping, names, step, steps},
    };
    use test_case::test_case;

    const TOY: u16 = 0x20;
    const CTRL: u16 = 0x10;
    const REQUEST: u16 = 0x1;
    const ACK: u16 = 0x4;
    const DUMP: u16 = 0x300;
    const ENOENT: i32 = 2;

    fn lookup() -> Sent {
        let mut payload = vec![];

        put_str(&mut payload, 2, "toy").unwrap();

        Sent {
            family: CTRL,
            flags: REQUEST | ACK,
            command: 3,
            payload,
        }
    }

    #[tokio::test]
    async fn a_do_gets_its_reply() {
        let mut kernel = Replay::default();

        kernel.family(TOY).reply(&Name("a")).unwrap();

        let mut client = Client::new(kernel);

        assert_eq!(client.call(&Get).await, Ok(Name("a")));
    }

    #[tokio::test]
    async fn a_do_with_no_reply_gets_its_ack() {
        let mut kernel = Replay::default();

        kernel.family(TOY).ack();

        let mut client = Client::new(kernel);

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn the_replay_keeps_the_requests() {
        let mut kernel = Replay::default();
        let mut ping = vec![];

        kernel.family(TOY).reply(&Name("a")).unwrap().ack();
        put(&mut ping, 1, &[7]).unwrap();

        let mut client = Client::new(kernel);

        client.call(&Get).await.unwrap();
        client.call(&Ping).await.unwrap();

        assert_eq!(
            client.transport().requests(),
            [
                lookup(),
                Sent {
                    family: TOY,
                    flags: REQUEST | ACK,
                    command: 2,
                    payload: vec![],
                },
                Sent {
                    family: TOY,
                    flags: REQUEST | ACK,
                    command: 1,
                    payload: ping,
                },
            ]
        );
    }

    #[test_case(Some("no such zone") ; "with a text")]
    #[test_case(None ; "with no text")]
    #[tokio::test]
    async fn an_error_carries_its_errno_and_its_text(text: Option<&str>) {
        let mut kernel = Replay::default();

        kernel.family(TOY).error(ENOENT, text);

        let mut client = Client::new(kernel);

        assert_eq!(
            client.call(&Ping).await,
            Err(Error::Kernel {
                errno: ENOENT,
                message: text.map(str::to_owned),
            })
        );
    }

    fn three() -> Replay {
        let mut kernel = Replay::default();

        kernel
            .family(TOY)
            .dump(&[&[Name("a"), Name("b")], &[], &[Name("c")]])
            .unwrap();

        kernel
    }

    #[tokio::test]
    async fn a_dump_gives_its_records_over_the_parts_as_given() {
        let mut client = Client::new(three());

        assert_eq!(
            names(&mut client).await,
            Ok(vec!["a".into(), "b".into(), "c".into()])
        );
    }

    #[tokio::test]
    async fn a_dump_request_carries_the_dump_flags() {
        let mut client = Client::new(three());

        names(&mut client).await.unwrap();

        assert_eq!(
            client.transport().requests().last().map(|x| x.flags),
            Some(REQUEST | DUMP)
        );
    }

    #[tokio::test]
    async fn an_interrupted_dump_ends_with_the_error() {
        let mut kernel = Replay::default();

        kernel.family(TOY).interrupted(&[&[Name("a")]]).unwrap();

        let mut client = Client::new(kernel);

        assert_eq!(
            steps(&mut client, 3).await,
            Ok(vec![step("a"), Err(Error::Interrupted), Ok(None)])
        );
    }

    #[tokio::test]
    async fn a_left_dump_is_drained_before_the_next_request() {
        let mut kernel = Replay::default();

        kernel
            .family(TOY)
            .dump(&[&[Name("a"), Name("b")], &[Name("c")]])
            .unwrap()
            .ack();

        let mut client = Client::new(kernel);

        client.dump(&Get).await.unwrap().next().await.unwrap();

        assert_eq!(client.call(&Ping).await, Ok(()));
    }

    #[tokio::test]
    async fn a_script_that_runs_out_is_an_error() {
        let mut kernel = Replay::default();

        kernel.family(TOY);

        let mut client = Client::new(kernel);

        assert_eq!(
            client.call(&Ping).await,
            Err(Error::Transport {
                kind: std::io::ErrorKind::UnexpectedEof,
                errno: None,
            })
        );
    }

    #[test_case(&[], 16, 0 ; "no netlink header")]
    #[test_case(&[16, 0, 0, 0, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 20, 16 ; "no generic header")]
    #[tokio::test]
    async fn a_request_shorter_than_its_headers_is_an_error(
        datagram: &[u8],
        need: usize,
        have: usize,
    ) {
        let mut kernel = Replay::default();

        assert_eq!(
            kernel.send(datagram).await,
            Err(Error::Truncated {
                set: "generic netlink request",
                need,
                have,
            })
        );
    }

    fn send<X: Send>(_: X) {}

    #[test]
    fn the_futures_over_a_replay_are_send() {
        send(async {
            let mut client = Client::new(Replay::default());

            client.call(&Ping).await?;

            client.dump(&Get).await?.next().await.map(drop)
        });
    }
}
