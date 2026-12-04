use crate::strict::PeerDumpRequest;
use netlinker::{Client, Error, Transport};

pub type Step = Result<Option<String>, Error>;

pub fn step(peer: &str) -> Step {
    Ok(Some(peer.to_owned()))
}

pub async fn peers<T: Transport>(client: &mut Client<T>) -> Result<Vec<String>, Error> {
    let mut xs = client.dump(&PeerDumpRequest).await?;
    let mut peers = vec![];

    while let Some(x) = xs.next().await? {
        peers.push(x.peer.to_owned());
    }

    Ok(peers)
}

pub async fn steps<T: Transport>(client: &mut Client<T>, n: usize) -> Result<Vec<Step>, Error> {
    let mut xs = client.dump(&PeerDumpRequest).await?;
    let mut steps = vec![];

    for _ in 0..n {
        steps.push(xs.next().await.map(|x| x.map(|x| x.peer.to_owned())));
    }

    Ok(steps)
}
