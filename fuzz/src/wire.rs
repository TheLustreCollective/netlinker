use netlinker::{Attrs, Error, Transport};
use std::{
    collections::VecDeque,
    future::{Future, ready},
    io::ErrorKind,
    iter,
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
        let datagrams = iter::from_fn(|| {
            let (len, rest) = input.split_first_chunk::<2>()?;
            let (x, after) = rest.split_at(usize::from(u16::from_le_bytes(*len)).min(rest.len()));

            input = after;

            Some(x)
        });

        Self {
            datagrams: datagrams.collect(),
        }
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

/// Polls `f` once. The transports here never wait, so `f` ends in that poll.
pub fn block_on<F: Future>(f: F) -> Poll<F::Output> {
    pin!(f).poll(&mut Context::from_waker(Waker::noop()))
}

/// Reads each attribute with each reader, and each nest to `depth` levels, and
/// gives the number of attributes that it read.
pub fn walk(set: &'static str, payload: &[u8], depth: usize) -> usize {
    Attrs::new(set, payload)
        .flatten()
        .map(|x| {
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

            1 + depth
                .checked_sub(1)
                .map_or(0, |depth| walk(set, x.bytes(), depth))
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::{Script, block_on, walk};
    use netlinker::{Error, Transport};
    use std::{io::ErrorKind, task::Poll};

    fn reads(input: &[u8]) -> Vec<Result<Vec<u8>, Error>> {
        let mut script = Script::new(input);

        (0..3)
            .map(|_| {
                let mut buf = vec![];

                match block_on(script.recv(&mut buf)) {
                    Poll::Ready(x) => x.map(|()| buf),
                    Poll::Pending => panic!("a script never waits"),
                }
            })
            .collect()
    }

    #[test]
    fn a_script_gives_each_datagram_then_the_end_of_the_input() {
        assert_eq!(
            reads(&[1, 0, 7, 5, 0, 8, 9]),
            [
                Ok(vec![7]),
                Ok(vec![8, 9]),
                Err(Error::Transport {
                    kind: ErrorKind::UnexpectedEof,
                    errno: None
                })
            ]
        );
    }

    #[test]
    fn block_on_gives_the_output_of_a_ready_future() {
        assert_eq!(block_on(async { 7 }), Poll::Ready(7));
    }

    #[test]
    fn walk_reads_a_nest_in_a_nest() {
        assert_eq!(walk("set", &[12, 0, 1, 0, 8, 0, 2, 0, 4, 0, 3, 0], 2), 3);
    }
}
