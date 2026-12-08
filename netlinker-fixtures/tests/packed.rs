use netlinker::{Client, Error, Replay, Transport};
use netlinker_fixtures::{
    capture::{Tap, capture},
    datagram::{DONE, DUMP, REQUEST, generic},
    peers,
    strict::PeerDump,
};

const GADGET: u16 = 0x20;

fn peer(peer: &str) -> PeerDump<'_> {
    PeerDump { peer }
}

fn names(n: usize) -> Vec<String> {
    (0..n).map(|x| format!("p{x}")).collect()
}

async fn datagrams(mut kernel: Replay) -> Result<Vec<Vec<u8>>, Error> {
    kernel
        .send(&generic(GADGET, REQUEST | DUMP, 1, &[]))
        .await?;

    let mut xs = vec![];

    loop {
        let mut buf = vec![];

        kernel.recv(&mut buf).await?;

        let done = kinds(&buf).contains(&DONE);

        xs.push(buf);

        if done {
            return Ok(xs);
        }
    }
}

fn kinds(datagram: &[u8]) -> Vec<u16> {
    let mut kinds = vec![];
    let mut rest = datagram;

    while let (Some(len), Some(kind)) = (
        rest.first_chunk::<4>(),
        rest.get(4..).and_then(<[u8]>::first_chunk::<2>),
    ) {
        kinds.push(u16::from_ne_bytes(*kind));

        let next = usize::try_from(u32::from_ne_bytes(*len))
            .expect("a length that fits")
            .next_multiple_of(4);

        rest = rest.get(next..).unwrap_or_default();
    }

    kinds
}

fn line(datagram: &[u8]) -> String {
    let kinds = kinds(datagram);

    let done = if kinds.contains(&DONE) { "yes" } else { "no" };

    format!(
        "{} bytes, {} messages, done {done}",
        datagram.len(),
        kinds.len()
    )
}

async fn lines(records: &[PeerDump<'_>], datagram: usize) -> Vec<String> {
    let mut kernel = Replay::default();

    kernel
        .dump_packed(records, datagram)
        .expect("records that encode");

    let xs = datagrams(kernel).await.expect("a whole dump");

    xs.iter().map(|x| line(x)).collect()
}

#[tokio::test]
async fn a_packed_dump_fills_each_datagram_with_whole_messages() {
    let records = [peer("a"), peer("b"), peer("c"), peer("d"), peer("e")];

    assert_eq!(
        lines(&records, 64).await,
        [
            "56 bytes, 2 messages, done no",
            "56 bytes, 2 messages, done no",
            "48 bytes, 2 messages, done yes",
        ]
    );
}

#[tokio::test]
async fn the_end_shares_the_last_datagram_when_it_fits() {
    assert_eq!(
        lines(&[peer("a")], 48).await,
        ["48 bytes, 2 messages, done yes"]
    );
}

#[tokio::test]
async fn the_end_goes_alone_when_the_last_datagram_is_full() {
    assert_eq!(
        lines(&[peer("a"), peer("b")], 56).await,
        [
            "56 bytes, 2 messages, done no",
            "20 bytes, 1 messages, done yes",
        ]
    );
}

#[tokio::test]
async fn a_message_above_the_size_goes_alone() {
    let long = "x".repeat(40);

    assert_eq!(
        lines(&[peer("a"), peer(&long), peer("b")], 40).await,
        [
            "28 bytes, 1 messages, done no",
            "68 bytes, 1 messages, done no",
            "28 bytes, 1 messages, done no",
            "20 bytes, 1 messages, done yes",
        ]
    );
}

#[tokio::test]
async fn a_packed_dump_with_no_records_is_its_end() {
    assert_eq!(lines(&[], 64).await, ["20 bytes, 1 messages, done yes"]);
}

fn packed(names: &[String]) -> Replay {
    let records = names.iter().map(|x| peer(x)).collect::<Vec<_>>();

    let mut kernel = Replay::default();

    kernel
        .family(GADGET)
        .dump_packed(&records, 512)
        .expect("records that encode");

    kernel
}

fn ends(peers: Vec<String>) -> (usize, Option<String>, Option<String>) {
    (peers.len(), peers.first().cloned(), peers.last().cloned())
}

#[tokio::test]
async fn a_client_reads_each_record_of_a_packed_dump_once_in_order() {
    let mut client = Client::new(packed(&names(100)));

    let xs = peers(&mut client).await.expect("a whole dump");

    assert_eq!(ends(xs), (100, Some("p0".into()), Some("p99".into())));
}

#[tokio::test]
async fn a_packed_message_has_the_bytes_of_the_same_message_in_a_dump() {
    let records = [peer("a"), peer("b"), peer("c")];

    let mut parts = Replay::default();

    parts.dump(&[&records]).expect("records that encode");

    let mut whole = Replay::default();

    whole
        .dump_packed(&records, 4096)
        .expect("records that encode");

    let parts = datagrams(parts).await.map(|x| x.concat());
    let whole = datagrams(whole).await.map(|x| x.concat());

    assert_eq!(parts, whole);
}

#[tokio::test]
async fn a_capture_of_a_packed_dump_replays_its_records() {
    let mut client = Client::new(Tap::new(packed(&names(50))));

    peers(&mut client).await.expect("a whole dump");

    let bytes = capture(&client.transport().log);
    let mut client = Client::new(Replay::from_capture(bytes).expect("a whole capture"));

    let xs = peers(&mut client).await.expect("a whole dump");

    assert_eq!(ends(xs), (50, Some("p0".into()), Some("p49".into())));
}

fn refused<T>(x: Result<T, Error>) -> Option<String> {
    x.err().map(|e| e.to_string())
}

fn oversize() -> String {
    "x".repeat(usize::from(u16::MAX))
}

#[test]
fn a_reply_with_a_record_that_does_not_encode_is_refused() {
    let long = oversize();

    assert_eq!(
        refused(Replay::default().reply(&peer(&long))),
        Some("link.peer: length 65540 does not fit in 16 bits".into())
    );
}

#[test]
fn a_packed_dump_with_a_record_that_does_not_encode_is_refused() {
    let long = oversize();

    assert_eq!(
        refused(Replay::default().dump_packed(&[peer(&long)], 4096)),
        Some("link.peer: length 65540 does not fit in 16 bits".into())
    );
}

#[tokio::test]
async fn a_dump_end_with_a_message_above_its_attribute_size_is_refused() {
    let mut kernel = Replay::default();

    kernel
        .dump_error(&[] as &[&[PeerDump<'_>]], 1, Some(&oversize()))
        .expect("records that encode");

    assert_eq!(
        refused(kernel.send(&generic(GADGET, REQUEST | DUMP, 1, &[])).await),
        Some("extended ack.msg: length 65540 does not fit in 16 bits".into())
    );
}
