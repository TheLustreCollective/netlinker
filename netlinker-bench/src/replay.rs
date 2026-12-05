use netlinker::{Client, Error, Replay, Transport};
use netlinker_fixtures::{
    capture::{Tap, capture},
    strict::SetRequest,
};
use std::{
    hint::black_box,
    io::ErrorKind,
    pin::pin,
    sync::Arc,
    task::{Context, Poll, Waker},
};

const GADGET: u16 = 0x20;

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

    ready(calls(&mut client, &crate::set(), requests))?;

    Ok(capture(&client.transport().log).into())
}

#[hotpath::measure]
pub fn routine((bytes, x, requests): (Arc<[u8]>, &SetRequest<'_>, usize)) -> Result<(), Error> {
    let mut client = Client::new(Replay::from_capture(black_box(bytes))?);

    ready(calls(&mut client, x, requests))
}
