mod capture;

use crate::{
    Encode, Error, Transport, put, put_str,
    wire::{
        ACK, ACK_TLVS, CAPPED, CTRL_FAMILY_ID, DONE, DUMP_INTR, ERROR, EXT_ACK_MSG, GENL_HEADER,
        HEADER, MULTI, Open, frame,
    },
};
use std::collections::VecDeque;

const CTRL_NEW_FAMILY: u8 = 1;

enum Answer {
    Nothing,
    Family(u16),
    Reply(Vec<u8>),
    Ack,
    Error {
        errno: i32,
        message: Option<String>,
    },
    Dump {
        layout: Layout,
        flags: u16,
        errno: i32,
        message: Option<String>,
    },
}

enum Layout {
    Parts(Vec<Vec<Vec<u8>>>),
    Packed {
        records: Vec<Vec<u8>>,
        datagram: usize,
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
/// its script, and keeps the requests of the script. A replay of a capture
/// answers from the capture first.
pub struct Replay {
    capture: capture::Capture,
    script: VecDeque<Answer>,
    datagrams: VecDeque<Vec<u8>>,
    requests: Vec<Sent>,
}

#[derive(Clone, Copy)]
struct To {
    header: [u8; HEADER],
    kind: u16,
    flags: u16,
    seq: u32,
    command: u8,
    version: u8,
}

impl Replay {
    /// A replay of a capture in the format of the crate docs. Each request must be the recorded one, apart from its
    /// sequence number, or [`Transport::send`] gives [`Error::Diverged`]. The
    /// replies of a request get the sequence number of the live request.
    ///
    /// The replay shares `bytes` and copies one datagram for each read. An
    /// `Arc` passes with no copy. The replay keeps no requests, and the script
    /// answers after the capture.
    ///
    /// A capture cut short replays its whole entries. The first request or read
    /// past the cut gives the transport error `UnexpectedEof`, as a script that
    /// runs out does.
    pub fn from_capture(bytes: impl Into<std::sync::Arc<[u8]>>) -> Result<Self, Error> {
        Ok(Self {
            capture: capture::Capture::new(bytes.into())?,
            ..Self::default()
        })
    }

    /// Answers a family lookup with `id`.
    pub fn family(&mut self, id: u16) -> &mut Self {
        self.script.push_back(Answer::Family(id));

        self
    }

    /// Answers a `do` request with the record `x`, then an ack when the
    /// request asks for one.
    pub fn reply(&mut self, x: &impl Encode) -> Result<&mut Self, Error> {
        self.script.push_back(Answer::Reply(payload(x)?));

        Ok(self)
    }

    /// Sends nothing for a request, as a kernel handler that returns with no
    /// reply does.
    pub fn nothing(&mut self) -> &mut Self {
        self.script.push_back(Answer::Nothing);

        self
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
        self.parts(parts, MULTI, 0, None)
    }

    /// As [`Replay::dump`], with the interrupted flag on the end of the dump.
    pub fn interrupted<R: Encode>(&mut self, parts: &[&[R]]) -> Result<&mut Self, Error> {
        self.parts(parts, MULTI | DUMP_INTR, 0, None)
    }

    pub fn dump_error<R: Encode>(
        &mut self,
        parts: &[&[R]],
        errno: i32,
        message: Option<&str>,
    ) -> Result<&mut Self, Error> {
        self.parts(parts, MULTI, errno, message)
    }

    /// Answers a dump with its records packed whole into datagrams of up to
    /// `datagram` bytes, and the end of the dump in the last one when it fits.
    pub fn dump_packed<R: Encode>(
        &mut self,
        records: &[R],
        datagram: usize,
    ) -> Result<&mut Self, Error> {
        let records = records.iter().map(payload).collect::<Result<_, _>>()?;

        self.script.push_back(Answer::Dump {
            layout: Layout::Packed { records, datagram },
            flags: MULTI,
            errno: 0,
            message: None,
        });

        Ok(self)
    }

    fn parts<R: Encode>(
        &mut self,
        parts: &[&[R]],
        flags: u16,
        errno: i32,
        message: Option<&str>,
    ) -> Result<&mut Self, Error> {
        let parts = parts
            .iter()
            .map(|xs| xs.iter().map(payload).collect())
            .collect::<Result<_, Error>>()?;

        self.script.push_back(Answer::Dump {
            layout: Layout::Parts(parts),
            flags,
            errno,
            message: message.map(str::to_owned),
        });

        Ok(self)
    }

    /// The requests that the script answered, in order.
    pub fn requests(&self) -> &[Sent] {
        &self.requests
    }

    /// True while a `recv` gives a datagram of the answer to the last request;
    /// false before the first request and once that answer is read to its end.
    ///
    /// ```no_run
    /// use netlinker::{Error, Replay, Transport};
    ///
    /// struct Watch {
    ///     replay: Replay,
    ///     ends: usize,
    /// }
    ///
    /// impl Transport for Watch {
    ///     async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
    ///         self.replay.send(datagram).await
    ///     }
    ///
    ///     async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
    ///         self.replay.recv(buf).await?;
    ///
    ///         if !self.replay.is_pending() {
    ///             self.ends += 1;
    ///         }
    ///
    ///         Ok(())
    ///     }
    /// }
    /// ```
    pub fn is_pending(&self) -> bool {
        self.capture.is_pending() || !self.datagrams.is_empty()
    }

    fn answer(&mut self, x: Answer, to: &To) -> Result<(), Error> {
        match x {
            Answer::Nothing => Ok(()),
            Answer::Family(id) => {
                let mut payload = vec![];

                put(&mut payload, CTRL_FAMILY_ID, &id.to_ne_bytes())
                    .map_err(|e| e.at("nlctrl family", "id"))?;

                let reply = To {
                    command: CTRL_NEW_FAMILY,
                    ..*to
                };

                self.answer_reply(&payload, &reply)
            }
            Answer::Reply(payload) => self.answer_reply(&payload, to),
            Answer::Ack => self.datagram(|buf| status(buf, to, 0, None)),
            Answer::Error { errno, message } => {
                self.datagram(|buf| status(buf, to, errno, message.as_deref()))
            }
            Answer::Dump {
                layout,
                flags,
                errno,
                message,
            } => {
                let mut end = vec![];

                let x = Mark {
                    kind: DONE,
                    flags,
                    request: &[],
                };

                x.write(&mut end, to.seq, errno, message.as_deref())?;

                self.dump_answer(layout, end, to)
            }
        }
    }

    fn answer_reply(&mut self, payload: &[u8], to: &To) -> Result<(), Error> {
        self.datagram(|buf| data(buf, to, 0, payload))?;

        match to.flags & ACK {
            0 => Ok(()),
            _ => self.datagram(|buf| status(buf, to, 0, None)),
        }
    }

    fn dump_answer(&mut self, layout: Layout, end: Vec<u8>, to: &To) -> Result<(), Error> {
        match layout {
            Layout::Parts(parts) => {
                for xs in parts {
                    self.datagram(|buf| xs.iter().try_for_each(|x| data(buf, to, MULTI, x)))?;
                }

                self.datagrams.push_back(end);

                Ok(())
            }
            Layout::Packed { records, datagram } => records
                .iter()
                .try_fold(vec![], |xs, x| {
                    let mut buf = vec![];

                    data(&mut buf, to, MULTI, x).map(|()| pack(xs, buf, datagram))
                })
                .map(|xs| self.datagrams.extend(pack(xs, end, datagram))),
        }
    }

    fn datagram(&mut self, f: impl FnOnce(&mut Vec<u8>) -> Result<(), Error>) -> Result<(), Error> {
        let mut buf = vec![];

        f(&mut buf)?;

        self.datagrams.push_back(buf);

        Ok(())
    }
}

fn payload(x: &impl Encode) -> Result<Vec<u8>, Error> {
    let mut buf = vec![];

    x.encode(&mut buf)?;

    Ok(buf)
}

fn pack(mut xs: Vec<Vec<u8>>, x: Vec<u8>, datagram: usize) -> Vec<Vec<u8>> {
    match xs.last_mut() {
        Some(last) if last.len().saturating_add(x.len()) <= datagram => last.extend(x),
        _ => xs.push(x),
    }

    xs
}

fn data(buf: &mut Vec<u8>, to: &To, flags: u16, payload: &[u8]) -> Result<(), Error> {
    let x = Open::begin(buf, to.kind, flags, to.seq);

    buf.extend_from_slice(&[to.command, to.version, 0, 0]);
    buf.extend_from_slice(payload);

    x.end(buf)
}

fn status(buf: &mut Vec<u8>, to: &To, errno: i32, message: Option<&str>) -> Result<(), Error> {
    let x = Mark {
        kind: ERROR,
        flags: CAPPED,
        request: &to.header,
    };

    x.write(buf, to.seq, errno, message)
}

struct Mark<'a> {
    kind: u16,
    flags: u16,
    request: &'a [u8],
}

impl Mark<'_> {
    fn write(
        &self,
        buf: &mut Vec<u8>,
        seq: u32,
        errno: i32,
        message: Option<&str>,
    ) -> Result<(), Error> {
        let flags = match message {
            None => self.flags,
            Some(_) => self.flags | ACK_TLVS,
        };

        let x = Open::begin(buf, self.kind, flags, seq);

        buf.extend_from_slice(&errno.saturating_neg().to_ne_bytes());
        buf.extend_from_slice(self.request);

        if let Some(text) = message {
            put_str(buf, EXT_ACK_MSG, text).map_err(|e| e.at("extended ack", "msg"))?;
        }

        x.end(buf)
    }
}

fn exhausted() -> Error {
    std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into()
}

impl Transport for Replay {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        if let Some(x) = self.capture.send(datagram) {
            return x;
        }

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
            flags: x.flags,
            seq: x.seq,
            command: *command,
            version: *version,
        };

        let answer = self.script.pop_front().ok_or_else(exhausted)?;

        self.answer(answer, &to)
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        if let Some(x) = self.capture.recv(buf) {
            return x;
        }

        let x = self.datagrams.pop_front().ok_or_else(exhausted)?;

        buf.clear();
        buf.extend_from_slice(&x);

        Ok(())
    }

    async fn try_recv(&mut self, buf: &mut Vec<u8>) -> Result<bool, Error> {
        if let Some(x) = self.capture.recv(buf) {
            return x.map(|()| true);
        }

        let Some(x) = self.datagrams.pop_front() else {
            return Ok(false);
        };

        buf.clear();
        buf.extend_from_slice(&x);

        Ok(true)
    }
}
