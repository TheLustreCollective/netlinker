use netlinker::{Client, Encode, Error, Replay, Sent, put};
use netlinker_fixtures::{
    batch::{BatchClient, Get, GetRequest, Inner, PutRequest},
    datagram::{ACK, REQUEST},
};

const BATCH: u16 = 32;

struct Id(u32);

impl Encode for Id {
    fn encode(&self, buf: &mut Vec<u8>) -> Result<(), Error> {
        put(buf, 2, &self.0.to_ne_bytes()).map_err(|e| e.at("target", "id"))
    }
}

fn get() -> GetRequest<'static> {
    GetRequest { name: vec!["a"] }
}

fn set() -> PutRequest<'static> {
    PutRequest {
        name: vec![],
        id: 4,
        port: 443,
        addr: 1,
        flag: false,
        label: "",
        blob: &[],
        inner: Inner { id: 6 },
        tags: vec![],
        inners: vec![],
    }
}

fn flags(x: &Replay) -> Vec<u16> {
    x.requests()
        .iter()
        .skip(1)
        .map(|x: &Sent| x.flags)
        .collect()
}

#[tokio::test]
async fn a_do_with_a_reply_asks_for_no_ack_and_ends_at_the_reply() {
    let mut kernel = Replay::default();

    kernel.family(BATCH).reply(&Id(7)).unwrap();

    let mut client = Client::new(kernel);
    let reply = BatchClient::new(&mut client).get(&get()).await;

    assert_eq!(
        (
            reply,
            flags(client.transport()),
            client.transport().is_pending()
        ),
        (Ok(Get { id: 7 }), vec![REQUEST], false)
    );
}

#[tokio::test]
async fn a_do_with_no_reply_asks_for_the_ack() {
    let mut kernel = Replay::default();

    kernel.family(BATCH).ack();

    let mut client = Client::new(kernel);
    let reply = BatchClient::new(&mut client).put(&set()).await;

    assert_eq!(
        (reply, flags(client.transport())),
        (Ok(()), vec![REQUEST | ACK])
    );
}

#[tokio::test]
async fn a_do_with_a_reply_and_no_answer_is_no_reply_and_the_next_do_gets_its_reply() {
    let mut kernel = Replay::default();

    kernel.family(BATCH).nothing().reply(&Id(8)).unwrap();

    let mut client = Client::new(kernel);
    let mut batch = BatchClient::new(&mut client);

    let first = batch.get(&get()).await;
    let second = batch.get(&get()).await;

    assert_eq!((first, second), (Err(Error::NoReply), Ok(Get { id: 8 })));
}

#[tokio::test]
async fn a_do_with_no_reply_and_no_ack_is_no_reply() {
    let mut kernel = Replay::default();

    kernel.family(BATCH).nothing();

    let mut client = Client::new(kernel);

    assert_eq!(
        BatchClient::new(&mut client).put(&set()).await,
        Err(Error::NoReply)
    );
}
