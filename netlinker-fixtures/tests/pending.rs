use netlinker::{Replay, Transport as _};
use netlinker_fixtures::{
    capture::{RECEIVED, SENT, capture, entry},
    datagram::{DONE, DUMP, ERROR, REQUEST, generic, message},
    raw,
    strict::PeerDump,
};
use test_case::test_case;

const GADGET: u16 = 0x20;
const MULTI: u16 = 0x2;
const ENOENT: i32 = 2;

enum Io<'a> {
    Send(&'a [u8]),
    Recv,
}

fn request(seq: u32) -> Vec<u8> {
    generic(GADGET, REQUEST | DUMP, seq, &[])
}

fn record(name: &[u8], seq: u32) -> Vec<u8> {
    generic(GADGET, MULTI, seq, &raw(1, name))
}

fn done(seq: u32) -> Vec<u8> {
    message(DONE, MULTI, seq, &[0; 4])
}

fn ack(seq: u32) -> Vec<u8> {
    message(ERROR, 0, seq, &[0; 4])
}

fn mark(x: &Replay) -> &'static str {
    if x.is_pending() { "pending" } else { "idle" }
}

async fn walk(kernel: &mut Replay, steps: &[Io<'_>]) -> String {
    let mut buf = vec![];
    let mut seen = vec![mark(kernel)];

    for x in steps {
        let step = match x {
            Io::Send(datagram) => kernel.send(datagram).await,
            Io::Recv => kernel.recv(&mut buf).await,
        };

        seen.push(step.map_or("failed", |()| mark(kernel)));
    }

    seen.join(" ")
}

fn replayed(entries: &[(u8, Vec<u8>)]) -> Replay {
    Replay::from_capture(capture(entries)).expect("a whole capture")
}

#[tokio::test]
async fn a_scripted_dump_of_two_parts_is_pending_until_its_end_is_read() {
    let mut kernel = Replay::default();

    kernel
        .dump(&[&[PeerDump { peer: "a" }], &[PeerDump { peer: "b" }]])
        .expect("records that encode");

    let seen = walk(
        &mut kernel,
        &[Io::Send(&request(1)), Io::Recv, Io::Recv, Io::Recv],
    )
    .await;

    assert_eq!(seen, "idle pending pending pending idle");
}

fn errored() -> Replay {
    let mut x = Replay::default();

    x.error(ENOENT, Some("no such zone"));

    x
}

fn acked() -> Replay {
    let mut x = Replay::default();

    x.ack();

    x
}

#[test_case(errored() ; "an error")]
#[test_case(acked() ; "an ack")]
#[tokio::test]
async fn a_scripted_status_is_pending_until_it_is_read(mut kernel: Replay) {
    let seen = walk(&mut kernel, &[Io::Send(&request(1)), Io::Recv]).await;

    assert_eq!(seen, "idle pending idle");
}

#[tokio::test]
async fn a_capture_with_the_done_in_its_last_datagram_ends_on_that_datagram() {
    let mut kernel = replayed(&[
        (SENT, request(1)),
        (RECEIVED, [record(b"a\0", 1), record(b"b\0", 1)].concat()),
        (RECEIVED, [record(b"c\0", 1), done(1)].concat()),
    ]);

    let seen = walk(&mut kernel, &[Io::Send(&request(1)), Io::Recv, Io::Recv]).await;

    assert_eq!(seen, "idle pending pending idle");
}

#[tokio::test]
async fn a_capture_answer_ends_at_the_next_recorded_request() {
    let mut kernel = replayed(&[
        (SENT, request(1)),
        (RECEIVED, ack(1)),
        (SENT, request(2)),
        (RECEIVED, ack(2)),
    ]);

    let steps = [
        Io::Send(&request(1)),
        Io::Recv,
        Io::Send(&request(2)),
        Io::Recv,
    ];

    assert_eq!(
        walk(&mut kernel, &steps).await,
        "idle pending idle pending idle"
    );
}

#[tokio::test]
async fn a_recorded_request_with_no_answer_is_not_pending_after_its_send() {
    let mut kernel = replayed(&[(SENT, request(1)), (SENT, request(2))]);

    assert_eq!(
        walk(&mut kernel, &[Io::Send(&request(1))]).await,
        "idle idle"
    );
}

#[tokio::test]
async fn a_capture_cut_short_is_not_pending_at_the_cut() {
    let mut bytes = capture(&[(SENT, request(1)), (RECEIVED, ack(1))]);

    let last = entry(RECEIVED, &done(1));

    bytes.extend(last.split_last().expect("a whole entry").1);

    let mut kernel = Replay::from_capture(bytes).expect("a capture with its header");

    assert_eq!(
        walk(&mut kernel, &[Io::Send(&request(1)), Io::Recv]).await,
        "idle pending idle"
    );
}

#[test_case(acked() ; "a script")]
#[test_case(replayed(&[(RECEIVED, ack(1)), (SENT, request(1)), (RECEIVED, ack(1))]) ; "a capture that starts with a read")]
fn nothing_is_pending_before_the_first_request(kernel: Replay) {
    assert!(!kernel.is_pending());
}
