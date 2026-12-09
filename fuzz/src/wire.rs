use netlinker::{Attrs, Error, Transport};
use std::{
    collections::VecDeque,
    future::{Future, ready},
    io::ErrorKind,
    pin::pin,
    task::{Context, Poll, Waker},
};

/// A transport that answers each read with the next datagram of the input and
/// fails once the input has no more. Each datagram is a 16-bit little-endian
/// length and that many bytes, or what is left.
pub struct Script<'a> {
    datagrams: VecDeque<&'a [u8]>,
}

impl<'a> Script<'a> {
    pub fn new(mut input: &'a [u8]) -> Self {
        let mut datagrams = VecDeque::new();

        while let Some(([l0, l1], rest)) = input.split_first_chunk::<2>() {
            let (x, after) =
                rest.split_at(usize::from(u16::from_le_bytes([*l0, *l1])).min(rest.len()));

            datagrams.push_back(x);
            input = after;
        }

        Self { datagrams }
    }
}

impl Transport for Script<'_> {
    fn send(&mut self, _: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Ok(()))
    }

    fn recv(&mut self, buf: &mut Vec<u8>) -> impl Future<Output = Result<(), Error>> + Send {
        let x = self.datagrams.pop_front().map(|x| {
            buf.clear();
            buf.extend_from_slice(x);
        });

        ready(x.ok_or(Error::Transport {
            kind: ErrorKind::UnexpectedEof,
            errno: None,
        }))
    }
}

/// Polls `f` to its end. The transports here never wait, so a pending poll is a bug.
pub fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);

    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(x) => x,
        Poll::Pending => panic!("a future waits on a transport that never waits"),
    }
}

/// Reads each attribute with each reader, and each nest to `depth` levels.
pub fn walk(set: &'static str, payload: &[u8], depth: usize) {
    for x in Attrs::new(set, payload).flatten() {
        _ = (
            x.u8(),
            x.u16(),
            x.u32(),
            x.u64(),
            x.i8(),
            x.i16(),
            x.i32(),
            x.i64(),
        );
        _ = (
            x.u16_be(),
            x.u32_be(),
            x.u64_be(),
            x.i16_be(),
            x.i32_be(),
            x.i64_be(),
        );
        _ = (x.uint(), x.sint(), x.str(), x.flag());

        if depth > 0 {
            walk(set, x.bytes(), depth - 1);
        }
    }
}
