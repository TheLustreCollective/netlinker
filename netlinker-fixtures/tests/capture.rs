use netlinker::{Client, Error, Place, Replay, Transport};
use netlinker_fixtures::{
    Step,
    capture::{Entry, HEAD, RECEIVED, SENT, Tap, capture, entry},
    datagram::{ACK, CTRL, ERROR, REQUEST, generic, message},
    device, peers, raw, steps,
    strict::{PeerDo, PeerDoRequest, PeerDump, PeerDumpRequest, SetRequest},
};
use std::io::ErrorKind;
use test_case::test_case;

const GADGET: u16 = 0x20;
const ENOENT: i32 = 2;
const EINVAL: i32 = 22;

fn set() -> SetRequest<'static> {
    SetRequest::from(&device())
}

fn peer(peer: &'static str) -> PeerDump<'static> {
    PeerDump { peer }
}

fn kernel() -> Replay {
    let mut x = Replay::default();

    x.family(GADGET)
        .reply(&PeerDo {
            peer: "a",
            speed: 10,
        })
        .expect("records that encode")
        .dump(&[&[peer("a"), peer("b")], &[], &[peer("c")]])
        .expect("records that encode")
        .error(ENOENT, Some("no such zone"))
        .dump_error(&[&[peer("a")]], EINVAL, Some("bad filter"))
        .expect("records that encode")
        .interrupted(&[&[peer("a")]])
        .expect("records that encode")
        .dump(&[&[peer("a"), peer("b")], &[peer("c")]])
        .expect("records that encode")
        .ack();

    x
}

#[derive(Debug, PartialEq)]
struct Seen {
    link: Result<(String, u32), Error>,
    peers: Result<Vec<String>, Error>,
    refused: Result<(), Error>,
    failed: Result<Vec<String>, Error>,
    interrupted: Result<Vec<Step>, Error>,
    after_left_dump: Result<(), Error>,
}

async fn left<T: Transport>(client: &mut Client<T>) -> Result<(), Error> {
    client.dump(&PeerDumpRequest).await?.next().await?;

    client.call(&set()).await
}

async fn session<T: Transport>(client: &mut Client<T>) -> Seen {
    Seen {
        link: client
            .call(&PeerDoRequest { peer: "a" })
            .await
            .map(|x| (x.peer.to_owned(), x.speed)),
        peers: peers(client).await,
        refused: client.call(&set()).await,
        failed: peers(client).await,
        interrupted: steps(client, 3).await,
        after_left_dump: left(client).await,
    }
}

async fn tapped() -> Vec<Entry> {
    let mut client = Client::new(Tap::new(kernel()));

    session(&mut client).await;

    client.transport().log.clone()
}

fn dump_end() -> Result<Vec<String>, Error> {
    Err(Error::Kernel {
        errno: EINVAL,
        message: Some("bad filter".into()),
        place: Place::DumpEnd,
    })
}

#[tokio::test]
async fn a_replayed_capture_keeps_the_place_of_an_error_at_the_dump_end() {
    let bytes = capture(&tapped().await);
    let mut client = Client::new(Replay::from_capture(bytes).expect("a whole capture"));

    assert_eq!(session(&mut client).await.failed, dump_end());
}

#[tokio::test]
async fn a_changed_request_names_the_first_byte_that_differs() {
    let bytes = capture(&tapped().await);
    let mut client = Client::new(Replay::from_capture(bytes).unwrap());

    assert!(matches!(
        client.call(&PeerDoRequest { peer: "b" }).await,
        Err(Error::Diverged { at: 24, .. })
    ));
}

#[tokio::test]
async fn only_the_replies_of_the_request_take_its_live_sequence_number() {
    let request = |seq| generic(CTRL, REQUEST | ACK, seq, &raw(2, b"gadget\0"));
    let reply = |seq| {
        [
            message(ERROR, 0, seq, &[0; 4]),
            message(ERROR, 0, 9, &[0; 4]),
        ]
        .concat()
    };
    let bytes = capture(&[(SENT, request(1)), (RECEIVED, reply(1))]);
    let mut kernel = Replay::from_capture(bytes).unwrap();
    let mut buf = vec![];

    kernel.send(&request(7)).await.unwrap();
    kernel.recv(&mut buf).await.unwrap();

    assert_eq!(buf, reply(7));
}

#[tokio::test]
async fn a_reply_before_the_first_request_is_read_first() {
    let first = message(ERROR, 0, 1, &[0; 4]);
    let bytes = capture(&[(RECEIVED, first.clone())]);
    let mut kernel = Replay::from_capture(bytes).unwrap();
    let mut buf = vec![];

    kernel.recv(&mut buf).await.unwrap();

    assert_eq!(buf, first);
}

#[test_case(0, b'X', Error::Magic ; "bad magic")]
#[test_case(4, 2, Error::CaptureVersion { version: 2 } ; "unknown version")]
#[test_case(HEAD, 0, Error::Direction { at: HEAD, byte: 0 } ; "bad direction")]
fn a_damaged_capture_names_its_fault(at: usize, byte: u8, fault: Error) {
    let mut bytes = capture(&[(SENT, generic(CTRL, REQUEST, 1, &[]))]);

    if let Some(x) = bytes.get_mut(at) {
        *x = byte;
    }

    assert_eq!(Replay::from_capture(bytes).err(), Some(fault));
}

#[test]
fn a_recorded_request_shorter_than_its_header_is_an_error() {
    let bytes = capture(&[(SENT, vec![0; 4])]);

    assert_eq!(
        Replay::from_capture(bytes).err(),
        Some(Error::Truncated {
            set: "recorded request",
            need: 16,
            have: 4,
        })
    );
}

#[test]
fn a_recorded_request_that_holds_its_seq_but_not_its_whole_header_is_an_error() {
    let bytes = capture(&[(SENT, vec![0; 14])]);

    assert_eq!(
        Replay::from_capture(bytes).err(),
        Some(Error::Truncated {
            set: "recorded request",
            need: 16,
            have: 14,
        })
    );
}

#[test]
fn a_capture_cut_inside_its_header_is_truncated() {
    let bytes = capture(&[]);

    assert_eq!(
        (0..HEAD)
            .map(|cut| Replay::from_capture(bytes.get(..cut).unwrap()).err())
            .collect::<Vec<_>>(),
        (0..HEAD)
            .map(|have| Some(Error::Truncated {
                set: "capture",
                need: HEAD,
                have,
            }))
            .collect::<Vec<_>>()
    );
}

type Outcome = Result<Vec<u8>, Error>;

async fn drive(kernel: &mut Replay, (direction, datagram): &Entry) -> Outcome {
    match *direction {
        SENT => kernel.send(datagram).await.map(|()| vec![]),
        _ => {
            let mut buf = vec![];

            kernel.recv(&mut buf).await.map(|()| buf)
        }
    }
}

fn whole(log: &[Entry], cut: usize) -> usize {
    log.iter()
        .scan(HEAD, |end, (_, x)| {
            *end += entry(0, x).len();

            Some(*end)
        })
        .take_while(|end| *end <= cut)
        .count()
}

async fn cut_replay(log: &[Entry], bytes: &[u8], cut: usize) -> Vec<Outcome> {
    let part = bytes.get(..cut).expect("a cut inside the capture");
    let mut kernel = Replay::from_capture(part).expect("a capture with its header");
    let mut seen = vec![];

    for x in log.iter().take(whole(log, cut) + 1) {
        seen.push(drive(&mut kernel, x).await);
    }

    seen
}

fn expected(log: &[Entry], cut: usize) -> Vec<Outcome> {
    let eof = Error::Transport {
        kind: ErrorKind::UnexpectedEof,
        errno: None,
    };

    log.iter()
        .take(whole(log, cut))
        .map(|(d, x)| Ok(if *d == SENT { vec![] } else { x.clone() }))
        .chain((whole(log, cut) < log.len()).then_some(Err(eof)))
        .collect()
}

#[tokio::test]
async fn a_capture_cut_at_each_byte_replays_its_whole_entries_then_runs_out() {
    let log = tapped().await;
    let bytes = capture(&log);
    let mut wrong = vec![];

    for cut in HEAD..=bytes.len() {
        if cut_replay(&log, &bytes, cut).await != expected(&log, cut) {
            wrong.push(cut);
        }
    }

    assert_eq!(wrong, Vec::<usize>::new());
}

mod record {
    use super::{ENOENT, Seen, dump_end, kernel, session, set, tapped};
    use netlinker::{Client, Error, Place, Record, Replay, Transport};
    use netlinker_fixtures::{
        capture::{HEAD, capture},
        datagram::{ACK, CTRL, REQUEST, generic},
        step,
    };
    use std::{
        io::{self, ErrorKind},
        pin::{Pin, pin},
        task::{Context, Poll, Waker},
    };
    use test_case::test_case;
    use tokio::io::AsyncWrite;

    fn scripted() -> Seen {
        Seen {
            link: Ok(("a".into(), 10)),
            peers: Ok(vec!["a".into(), "b".into(), "c".into()]),
            refused: Err(Error::Kernel {
                errno: ENOENT,
                message: Some("no such zone".into()),
                place: Place::ErrorMessage,
            }),
            failed: dump_end(),
            interrupted: Ok(vec![step("a"), Err(Error::Interrupted), Ok(None)]),
            after_left_dump: Ok(()),
        }
    }

    async fn replayed(bytes: &[u8]) -> Seen {
        let mut client = Client::new(Replay::from_capture(bytes).expect("a whole capture"));

        session(&mut client).await
    }

    async fn recorded() -> (Seen, Vec<u8>) {
        let record = Record::start(kernel(), vec![])
            .await
            .expect("a sink in memory");
        let mut client = Client::new(record);
        let seen = session(&mut client).await;
        let (_, bytes) = client
            .into_transport()
            .finish()
            .await
            .expect("a sink in memory");

        (seen, bytes)
    }

    #[tokio::test]
    async fn a_record_passes_each_result_through() {
        let (seen, _) = recorded().await;

        assert_eq!(seen, scripted());
    }

    #[tokio::test]
    async fn a_record_writes_each_datagram_that_passes_in_the_capture_format() {
        let (_, bytes) = recorded().await;

        assert_eq!(bytes, capture(&tapped().await));
    }

    #[tokio::test]
    async fn a_recording_of_a_do_dumps_an_error_and_a_left_dump_replays_as_it_ran() {
        let (_, bytes) = recorded().await;

        assert_eq!(replayed(&bytes).await, scripted());
    }

    #[derive(Clone, Copy)]
    enum Then {
        Fails,
        Stalls,
    }

    struct Room {
        left: usize,
        then: Then,
    }

    impl AsyncWrite for Room {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            let n = buf.len().min(self.left);

            self.left -= n;

            match (n, self.then) {
                (0, Then::Fails) => Poll::Ready(Err(ErrorKind::StorageFull.into())),
                (0, Then::Stalls) => Poll::Pending,
                (n, _) => Poll::Ready(Ok(n)),
            }
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    const fn full(left: usize) -> Room {
        Room {
            left,
            then: Then::Fails,
        }
    }

    const FULL: Error = Error::Sink {
        kind: ErrorKind::StorageFull,
        errno: None,
    };

    async fn failure(room: usize) -> Option<Error> {
        match Record::start(kernel(), full(room)).await {
            Ok(x) => Client::new(x).call(&set()).await.err(),
            Err(e) => Some(e),
        }
    }

    #[test_case(0 ; "at the start")]
    #[test_case(HEAD ; "at the first request")]
    #[tokio::test]
    async fn a_sink_error_reaches_the_caller(room: usize) {
        assert_eq!(failure(room).await, Some(FULL));
    }

    struct Lent<'a>(&'a mut Replay);

    impl Transport for Lent<'_> {
        async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
            self.0.send(datagram).await
        }

        async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
            self.0.recv(buf).await
        }
    }

    fn request() -> Vec<u8> {
        generic(CTRL, REQUEST | ACK, 1, &[])
    }

    fn acks() -> Replay {
        let mut x = Replay::default();

        x.ack().ack();

        x
    }

    async fn failed(kernel: &mut Replay) -> Record<Lent<'_>, Room> {
        let mut x = Record::start(Lent(kernel), full(HEAD))
            .await
            .expect("room for the header");

        x.send(&request()).await.expect_err("no room for the entry");

        x
    }

    #[tokio::test]
    async fn after_a_sink_error_a_send_does_not_reach_the_transport() {
        let mut kernel = acks();
        let second = failed(&mut kernel).await.send(&request()).await;

        assert_eq!((second, kernel.requests().len()), (Err(FULL), 1));
    }

    #[tokio::test]
    async fn after_a_sink_error_finish_gives_the_error() {
        let mut kernel = acks();

        assert_eq!(failed(&mut kernel).await.finish().await.err(), Some(FULL));
    }

    fn once<F: Future>(x: F) -> Poll<F::Output> {
        pin!(x).poll(&mut Context::from_waker(Waker::noop()))
    }

    #[tokio::test]
    async fn a_send_dropped_inside_its_entry_leaves_a_record_that_refuses_the_next_call() {
        let room = Room {
            left: HEAD + 1,
            then: Then::Stalls,
        };
        let mut x = Record::start(acks(), room)
            .await
            .expect("room for the header");

        assert_eq!(
            (once(x.send(&request())), once(x.send(&request()))),
            (
                Poll::Pending,
                Poll::Ready(Err(Error::Sink {
                    kind: ErrorKind::WriteZero,
                    errno: None,
                }))
            )
        );
    }
}
