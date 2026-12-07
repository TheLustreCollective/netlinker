use netlinker::{Client, Error, Place, Replay, Sent, Transport as _};
use netlinker_fixtures::{
    datagram::{ACK, CTRL, DUMP, REQUEST},
    device, encoded, peers, raw, step, steps,
    strict::{PeerDo, PeerDoRequest, PeerDump, PeerDumpRequest, SetRequest},
};
use test_case::test_case;

const GADGET: u16 = 0x20;
const ENOENT: i32 = 2;
const EINVAL: i32 = 22;

fn set() -> SetRequest<'static> {
    SetRequest::from(&device())
}

fn link() -> PeerDo<'static> {
    PeerDo {
        peer: "a",
        speed: 10,
    }
}

fn lookup() -> Sent {
    Sent {
        family: CTRL,
        flags: REQUEST | ACK,
        command: 3,
        payload: raw(2, b"gadget\0"),
    }
}

#[tokio::test]
async fn a_do_gets_its_reply() {
    let mut kernel = Replay::default();

    kernel.family(GADGET).reply(&link()).unwrap();

    let mut client = Client::new(kernel);

    assert_eq!(client.call(&PeerDoRequest { peer: "a" }).await, Ok(link()));
}

#[tokio::test]
async fn a_do_with_no_reply_gets_its_ack() {
    let mut kernel = Replay::default();

    kernel.family(GADGET).ack();

    let mut client = Client::new(kernel);

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn the_replay_keeps_the_requests() {
    let mut kernel = Replay::default();

    kernel.family(GADGET).reply(&link()).unwrap().ack();

    let mut client = Client::new(kernel);

    client.call(&PeerDoRequest { peer: "a" }).await.unwrap();
    client.call(&set()).await.unwrap();

    assert_eq!(
        client.transport().requests(),
        [
            lookup(),
            Sent {
                family: GADGET,
                flags: REQUEST | ACK,
                command: 3,
                payload: raw(1, b"a\0"),
            },
            Sent {
                family: GADGET,
                flags: REQUEST | ACK,
                command: 4,
                payload: encoded(&set()),
            },
        ]
    );
}

#[test_case(Some("no such zone") ; "with a text")]
#[test_case(None ; "with no text")]
#[tokio::test]
async fn an_error_carries_its_errno_and_its_text(text: Option<&str>) {
    let mut kernel = Replay::default();

    kernel.family(GADGET).error(ENOENT, text);

    let mut client = Client::new(kernel);

    assert_eq!(
        client.call(&set()).await,
        Err(Error::Kernel {
            errno: ENOENT,
            message: text.map(str::to_owned),
            place: Place::ErrorMessage,
        })
    );
}

fn three() -> Replay {
    let mut kernel = Replay::default();

    kernel
        .family(GADGET)
        .dump(&[
            &[PeerDump { peer: "a" }, PeerDump { peer: "b" }],
            &[],
            &[PeerDump { peer: "c" }],
        ])
        .expect("records that encode");

    kernel
}

#[tokio::test]
async fn a_dump_gives_its_records_over_the_parts_as_given() {
    let mut client = Client::new(three());

    assert_eq!(
        peers(&mut client).await,
        Ok(vec!["a".into(), "b".into(), "c".into()])
    );
}

#[tokio::test]
async fn a_dump_request_carries_the_dump_flags() {
    let mut client = Client::new(three());

    peers(&mut client).await.unwrap();

    assert_eq!(
        client.transport().requests().last().map(|x| x.flags),
        Some(REQUEST | DUMP)
    );
}

#[tokio::test]
async fn an_interrupted_dump_ends_with_the_error() {
    let mut kernel = Replay::default();

    kernel
        .family(GADGET)
        .interrupted(&[&[PeerDump { peer: "a" }]])
        .unwrap();

    let mut client = Client::new(kernel);

    assert_eq!(
        steps(&mut client, 3).await,
        Ok(vec![step("a"), Err(Error::Interrupted), Ok(None)])
    );
}

#[test_case(Some("bad filter") ; "with a text")]
#[test_case(None ; "with no text")]
#[tokio::test]
async fn a_dump_error_ends_the_dump_after_its_records_at_the_dump_end(text: Option<&str>) {
    let mut kernel = Replay::default();

    kernel
        .family(GADGET)
        .dump_error(&[&[PeerDump { peer: "a" }]], EINVAL, text)
        .expect("records that encode");

    let mut client = Client::new(kernel);

    assert_eq!(
        steps(&mut client, 3).await,
        Ok(vec![
            step("a"),
            Err(Error::Kernel {
                errno: EINVAL,
                message: text.map(str::to_owned),
                place: Place::DumpEnd,
            }),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_left_dump_is_drained_before_the_next_request() {
    let mut kernel = Replay::default();

    kernel
        .family(GADGET)
        .dump(&[
            &[PeerDump { peer: "a" }, PeerDump { peer: "b" }],
            &[PeerDump { peer: "c" }],
        ])
        .unwrap()
        .ack();

    let mut client = Client::new(kernel);

    client
        .dump(&PeerDumpRequest)
        .await
        .unwrap()
        .next()
        .await
        .unwrap();

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn a_script_that_runs_out_is_an_error() {
    let mut kernel = Replay::default();

    kernel.family(GADGET);

    let mut client = Client::new(kernel);

    assert_eq!(
        client.call(&set()).await,
        Err(Error::Transport {
            kind: std::io::ErrorKind::UnexpectedEof,
            errno: None,
        })
    );
}

#[test_case(&[], 16, 0 ; "no netlink header")]
#[test_case(&[16, 0, 0, 0, 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 20, 16 ; "no generic header")]
#[tokio::test]
async fn a_request_shorter_than_its_headers_is_an_error(datagram: &[u8], need: usize, have: usize) {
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

        client.call(&set()).await?;

        client.dump(&PeerDumpRequest).await?.next().await.map(drop)
    });
}
