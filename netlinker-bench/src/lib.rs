pub mod counts;

use netlinker::{Client, Decode, Encode, Error, Replay, Transport};
use netlinker_fixtures::{
    capture::{Tap, capture},
    device, encoded,
    strict::{Get, Mode, SetRequest, Stat},
};
use std::{
    hint::black_box,
    io::ErrorKind,
    pin::pin,
    sync::Arc,
    task::{Context, Poll, Waker},
};

const GADGET: u16 = 0x20;

pub fn stat() -> Vec<u8> {
    encoded(&Stat {
        id: 1,
        mode: Mode::Busy,
        counter: 2,
    })
}

pub fn get() -> Vec<u8> {
    encoded(&device())
}

pub fn set() -> SetRequest<'static> {
    SetRequest::from(&device())
}

fn ready<T>(x: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    match pin!(x).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(x) => x,
        Poll::Pending => Err(std::io::Error::from(ErrorKind::WouldBlock).into()),
    }
}

async fn calls<T: Transport>(
    client: &mut Client<T>,
    x: &SetRequest<'_>,
    requests: usize,
) -> Result<(), Error> {
    for _ in 0..requests {
        client.call(x).await?;
    }

    Ok(())
}

/// A capture of a family lookup and `requests` acked set requests.
pub fn session(requests: usize) -> Result<Arc<[u8]>, Error> {
    let mut kernel = Replay::default();

    kernel.family(GADGET);

    for _ in 0..requests {
        kernel.ack();
    }

    let mut client = Client::new(Tap::new(kernel));

    ready(calls(&mut client, &set(), requests))?;

    Ok(capture(&client.transport().log).into())
}

pub mod routine {
    use super::{
        Arc, Client, Decode, Encode, Error, Get, Replay, SetRequest, Stat, black_box, calls, ready,
    };

    #[hotpath::measure]
    pub fn decode_stat(x: &[u8]) -> Result<Stat, Error> {
        Stat::decode(black_box(x))
    }

    #[hotpath::measure]
    pub fn decode_get(x: &[u8]) -> Result<Get<'_>, Error> {
        Get::decode(black_box(x))
    }

    #[hotpath::measure]
    pub fn encode_set((x, mut buf): (&SetRequest<'_>, Vec<u8>)) -> Result<Vec<u8>, Error> {
        black_box(x).encode(&mut buf)?;

        Ok(buf)
    }

    #[hotpath::measure]
    pub fn replay((bytes, x, requests): (Arc<[u8]>, &SetRequest<'_>, usize)) -> Result<(), Error> {
        let mut client = Client::new(Replay::from_capture(black_box(bytes))?);

        ready(calls(&mut client, x, requests))
    }
}
