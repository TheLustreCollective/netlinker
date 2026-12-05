use crate::{
    Encode, Error, Transport,
    capture::{Direction, entries},
    put, put_str,
    wire::{
        ACK_TLVS, CAPPED, CTRL_FAMILY_ID, DONE, DUMP_INTR, ERROR, EXT_ACK_MSG, GENL_HEADER, HEADER,
        MULTI, Open, frame,
    },
};
use std::{collections::VecDeque, ops::Range};

const SEQ: Range<usize> = 8..12;

enum Answer {
    Family(u16),
    Reply(Vec<u8>),
    Ack,
    Error {
        errno: i32,
        message: Option<String>,
    },
    Dump {
        parts: Vec<Vec<Vec<u8>>>,
        done: u16,
    },
    Recorded {
        request: Vec<u8>,
        seq: u32,
        replies: Vec<Vec<u8>>,
    },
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
    /// A replay of a capture in the format of the crate docs. Each request must be the recorded one, apart from its
    /// sequence number, or [`Transport::send`] gives [`Error::Diverged`]. The
    /// replies of a request get the sequence number of the live request.
    ///
    /// A capture cut short replays its whole entries. The first request or read
    /// past the cut gives the transport error `UnexpectedEof`, as a script that
    /// runs out does.
    pub fn from_capture(bytes: &[u8]) -> Result<Self, Error> {
        let mut x = Self::default();

        for entry in entries(bytes)? {
            let (direction, datagram) = entry?;

            x.load(direction, datagram)?;
        }

        Ok(x)
    }

    fn load(&mut self, direction: Direction, datagram: &[u8]) -> Result<(), Error> {
        match (direction, self.script.back_mut()) {
            (Direction::Sent, _) => self.script.push_back(Answer::Recorded {
                request: datagram.to_vec(),
                seq: seq(datagram).ok_or(Error::Truncated {
                    set: "recorded request",
                    need: HEADER,
                    have: datagram.len(),
                })?,
                replies: vec![],
            }),
            (Direction::Received, Some(Answer::Recorded { replies, .. })) => {
                replies.push(datagram.to_vec());
            }
            (Direction::Received, _) => self.datagrams.push_back(datagram.to_vec()),
        }

        Ok(())
    }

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

    fn answer(&mut self, x: Answer, to: &To, live: &[u8]) -> Result<(), Error> {
        match x {
            Answer::Recorded {
                request,
                seq,
                replies,
            } => match differs(&request, live) {
                Some(at) => Err(Error::Diverged {
                    at,
                    recorded: request,
                    live: live.to_vec(),
                }),
                None => {
                    self.datagrams
                        .extend(replies.into_iter().map(|x| renumber(x, seq, to.seq)));

                    Ok(())
                }
            },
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

fn seq(datagram: &[u8]) -> Option<u32> {
    datagram
        .get(SEQ)
        .and_then(|x| x.try_into().ok())
        .map(u32::from_ne_bytes)
}

fn differs(recorded: &[u8], live: &[u8]) -> Option<usize> {
    recorded
        .iter()
        .zip(live)
        .zip(0..)
        .find(|&((a, b), at)| a != b && !SEQ.contains(&at))
        .map(|(_, at)| at)
        .or_else(|| (recorded.len() != live.len()).then(|| recorded.len().min(live.len())))
}

fn renumber(mut datagram: Vec<u8>, from: u32, to: u32) -> Vec<u8> {
    let mut at = 0;

    while let Some(Ok(x)) = frame(&datagram, at) {
        let (seq, next) = (x.seq, x.next);

        if seq == from
            && let Some(x) = datagram.get_mut(at + SEQ.start..at + SEQ.end)
        {
            x.copy_from_slice(&to.to_ne_bytes());
        }

        at = next;
    }

    datagram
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
            return Err(short(HEADER + GENL_HEADER));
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

        self.answer(answer, &to, datagram)
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        let x = self.datagrams.pop_front().ok_or_else(exhausted)?;

        buf.clear();
        buf.extend_from_slice(&x);

        Ok(())
    }
}
