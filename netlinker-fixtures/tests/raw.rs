use netlinker::{Client, Error, Place, RawReplies, RawReply, RawRequest, Transport};
use netlinker_fixtures::{
    datagram::{
        ACK, ACK_TLVS, CTRL, DONE, DUMP, DUMP_INTR, ERROR, Io, Ordered, REQUEST, Wire, message,
    },
    device, raw,
    strict::{PeerDo, PeerDoRequest, SetRequest},
};
use test_case::test_case;

const GADGET: u16 = 0x20;
const ENOENT: i32 = 2;
const EINVAL: i32 = 22;
const ECHO: u16 = 0x8;
const PEER: u8 = 6;
const BEGIN: u8 = 5;

fn name(x: &str) -> Vec<u8> {
    [x.as_bytes(), &[0]].concat()
}

fn generic(kind: u16, flags: u16, seq: u32, command: u8, attrs: &[u8]) -> Vec<u8> {
    message(
        kind,
        flags,
        seq,
        &[[command, 2, 0, 0].as_slice(), attrs].concat(),
    )
}

fn record(seq: u32, peer: &str) -> Vec<u8> {
    generic(GADGET, 0, seq, PEER, &raw(1, &name(peer)))
}

fn interrupted(seq: u32, peer: &str) -> Vec<u8> {
    generic(GADGET, DUMP_INTR, seq, PEER, &raw(1, &name(peer)))
}

fn lookup(seq: u32, id: u16) -> Vec<u8> {
    let attrs = [raw(2, &name("gadget")), raw(1, &id.to_ne_bytes())].concat();

    [
        generic(CTRL, 0, seq, 1, &attrs),
        status(ERROR, seq, 0, None),
    ]
    .concat()
}

fn status(kind: u16, seq: u32, errno: i32, text: Option<&str>) -> Vec<u8> {
    let request = match kind {
        ERROR => message(GADGET, REQUEST, seq, &[]),
        _ => vec![],
    };

    let (flags, tlvs) = match text {
        None => (0, vec![]),
        Some(x) => (ACK_TLVS, raw(1, &name(x))),
    };

    message(
        kind,
        flags,
        seq,
        &[&(-errno).to_ne_bytes()[..], &request, &tlvs].concat(),
    )
}

fn kernel(xs: impl IntoIterator<Item = Vec<u8>>) -> Client<Wire> {
    Client::new(Wire {
        incoming: [lookup(1, GADGET)].into_iter().chain(xs).collect(),
        sent: vec![],
    })
}

const fn request(flags: u16, attributes: &[u8]) -> RawRequest<'_> {
    RawRequest {
        family: GADGET,
        command: PEER,
        version: 2,
        flags,
        attributes,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Message(u8, u8, Vec<u8>),
    Ack,
    Done,
}

impl From<RawReply<'_>> for Seen {
    fn from(x: RawReply<'_>) -> Self {
        match x {
            RawReply::Message {
                command,
                version,
                attributes,
            } => Self::Message(command, version, attributes.to_vec()),
            RawReply::Ack => Self::Ack,
            RawReply::Done => Self::Done,
        }
    }
}

type Step = Result<Option<Seen>, Error>;

fn peer(x: &str) -> Step {
    Ok(Some(Seen::Message(PEER, 2, raw(1, &name(x)))))
}

async fn read(replies: &mut RawReplies<'_, Wire>, n: usize) -> Vec<Step> {
    let mut steps = vec![];

    for _ in 0..n {
        steps.push(replies.next().await.map(|x| x.map(Seen::from)));
    }

    steps
}

const CALL: RawRequest<'_> = RawRequest::call(GADGET, PEER, 2, &[]);

const DUMP_PEERS: RawRequest<'_> = RawRequest::dump(GADGET, PEER, 2, &[]);

#[test]
fn a_raw_call_has_the_flags_of_a_do_that_asks_for_an_ack() {
    assert_eq!(
        RawRequest::call(GADGET, PEER, 2, &[1]),
        RawRequest {
            family: GADGET,
            command: PEER,
            version: 2,
            flags: REQUEST | ACK,
            attributes: &[1],
        }
    );
}

#[test]
fn a_raw_dump_has_the_flags_of_a_dump() {
    assert_eq!(
        RawRequest::dump(GADGET, PEER, 2, &[1]),
        RawRequest {
            family: GADGET,
            command: PEER,
            version: 2,
            flags: REQUEST | DUMP,
            attributes: &[1],
        }
    );
}

async fn steps(
    client: &mut Client<Wire>,
    request: RawRequest<'_>,
    n: usize,
) -> Result<Vec<Step>, Error> {
    client.family_id("gadget").await?;

    let mut replies = client.raw(&request).await?;

    Ok(read(&mut replies, n).await)
}

#[tokio::test]
async fn a_raw_do_gives_its_reply_then_the_ack() {
    let mut client = kernel([[record(2, "a"), status(ERROR, 2, 0, None)].concat()]);

    assert_eq!(
        steps(&mut client, CALL, 3).await,
        Ok(vec![peer("a"), Ok(Some(Seen::Ack)), Ok(None)])
    );
}

#[tokio::test]
async fn a_raw_dump_gives_its_records_then_the_end() {
    let mut client = kernel([
        [record(2, "a"), record(2, "b")].concat(),
        [record(2, "c"), status(DONE, 2, 0, None)].concat(),
    ]);

    assert_eq!(
        steps(&mut client, DUMP_PEERS, 5).await,
        Ok(vec![
            peer("a"),
            peer("b"),
            peer("c"),
            Ok(Some(Seen::Done)),
            Ok(None)
        ])
    );
}

#[test_case(ERROR, None, Place::ErrorMessage ; "an error message with no text")]
#[test_case(ERROR, Some("bad peer"), Place::ErrorMessage ; "an error message with a text")]
#[test_case(DONE, None, Place::DumpEnd ; "the end of a dump with no text")]
#[test_case(DONE, Some("bad filter"), Place::DumpEnd ; "the end of a dump with a text")]
#[tokio::test]
async fn a_kernel_error_ends_the_raw_answer_with_its_place(
    kind: u16,
    text: Option<&str>,
    place: Place,
) {
    let mut client = kernel([[record(2, "a"), status(kind, 2, EINVAL, text)].concat()]);

    assert_eq!(
        steps(&mut client, DUMP_PEERS, 3).await,
        Ok(vec![
            peer("a"),
            Err(Error::Kernel {
                errno: EINVAL,
                message: text.map(str::to_owned),
                place,
            }),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn the_interrupted_flag_is_an_error_at_its_raw_message() {
    let mut client = kernel([[
        record(2, "a"),
        interrupted(2, "b"),
        record(2, "c"),
        status(DONE, 2, 0, None),
    ]
    .concat()]);

    assert_eq!(
        steps(&mut client, DUMP_PEERS, 6).await,
        Ok(vec![
            peer("a"),
            Err(Error::Interrupted),
            peer("b"),
            peer("c"),
            Ok(Some(Seen::Done)),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_raw_answer_gives_a_message_with_an_event_command() {
    let mut client =
        kernel([[generic(GADGET, 0, 2, BEGIN, &[]), status(DONE, 2, 0, None)].concat()]);

    assert_eq!(
        steps(&mut client, DUMP_PEERS, 2).await,
        Ok(vec![
            Ok(Some(Seen::Message(BEGIN, 2, vec![]))),
            Ok(Some(Seen::Done))
        ])
    );
}

#[tokio::test]
async fn a_raw_answer_refuses_a_wrong_sequence_number_at_its_step_and_reads_on() {
    let mut client =
        kernel([[record(7, "old"), record(2, "a"), status(DONE, 2, 0, None)].concat()]);

    assert_eq!(
        steps(&mut client, DUMP_PEERS, 3).await,
        Ok(vec![
            Err(Error::WrongSequence {
                seq: 7,
                expected: 2
            }),
            peer("a"),
            Ok(Some(Seen::Done))
        ])
    );
}

#[tokio::test]
async fn a_raw_request_goes_out_as_the_caller_gave_it() {
    let attributes = [0xff, 0xff, 1];
    let mut client = kernel([status(ERROR, 2, 0, None)]);

    client.family_id("gadget").await.unwrap();

    client
        .raw(&request(REQUEST | ECHO, &attributes))
        .await
        .unwrap();

    assert_eq!(
        client.transport().sent.last(),
        Some(&generic(GADGET, REQUEST | ECHO, 2, PEER, &attributes))
    );
}

#[tokio::test]
async fn a_left_raw_answer_is_drained_before_the_next_request() {
    let mut client = kernel([
        [record(2, "a"), record(2, "b")].concat(),
        [record(2, "c"), status(DONE, 2, 0, None)].concat(),
        status(ERROR, 3, 0, None),
    ]);

    client.family_id("gadget").await.unwrap();

    client.raw(&DUMP_PEERS).await.unwrap().next().await.unwrap();

    assert_eq!(client.call(&SetRequest::from(&device())).await, Ok(()));
}

#[tokio::test]
async fn a_left_raw_answer_is_read_to_its_end_before_the_next_request_is_sent() {
    let wire = kernel([
        [record(2, "a"), record(2, "b")].concat(),
        record(2, "c"),
        status(DONE, 2, 0, None),
        status(ERROR, 3, 0, None),
    ])
    .into_transport();

    let mut client = Client::new(Ordered::from(wire));

    client.family_id("gadget").await.unwrap();

    client.raw(&DUMP_PEERS).await.unwrap().next().await.unwrap();

    client.call(&SetRequest::from(&device())).await.unwrap();

    assert_eq!(
        client.transport().order,
        [
            Io::Send,
            Io::Recv,
            Io::Send,
            Io::Recv,
            Io::Recv,
            Io::Recv,
            Io::Send,
            Io::Recv
        ]
    );
}

#[tokio::test]
async fn a_request_after_a_left_raw_answer_is_not_sent_when_the_drain_fails() {
    let mut client = kernel([record(2, "a")]);

    client.family_id("gadget").await.unwrap();
    client.raw(&DUMP_PEERS).await.unwrap();

    _ = client.call(&SetRequest::from(&device())).await;

    assert_eq!(client.transport().sent.len(), 2);
}

#[tokio::test]
async fn a_typed_call_follows_a_raw_exchange_on_one_client() {
    let mut client = kernel([status(ERROR, 2, 0, None), status(ERROR, 3, 0, None)]);

    steps(&mut client, CALL, 2).await.unwrap();

    assert_eq!(client.call(&SetRequest::from(&device())).await, Ok(()));
}

#[tokio::test]
async fn the_family_id_of_a_present_family_is_its_id() {
    let mut client = kernel([]);

    assert_eq!(client.family_id("gadget").await, Ok(GADGET));
}

#[tokio::test]
async fn the_family_id_is_looked_up_one_time() {
    let mut client = kernel([]);

    client.family_id("gadget").await.unwrap();
    client.family_id("gadget").await.unwrap();

    assert_eq!(client.transport().sent.len(), 1);
}

#[tokio::test]
async fn the_family_id_of_an_absent_family_is_no_family() {
    let mut client = Client::new(Wire {
        incoming: [status(ERROR, 1, ENOENT, None)].into(),
        sent: vec![],
    });

    assert_eq!(
        client.family_id("gadget").await,
        Err(Error::NoFamily { name: "gadget" })
    );
}

#[tokio::test]
async fn an_absent_family_is_looked_up_again() {
    let mut client = Client::new(Wire {
        incoming: [status(ERROR, 1, ENOENT, None), lookup(2, GADGET)].into(),
        sent: vec![],
    });

    _ = client.family_id("gadget").await;

    assert_eq!(client.family_id("gadget").await, Ok(GADGET));
}

async fn end_after_one_step<T: Transport>(client: &mut Client<T>) -> Result<(), Error> {
    client.family_id("gadget").await?;

    let mut replies = client.raw(&request(REQUEST, &[])).await?;

    replies.next().await?;
    replies.end();

    Ok(())
}

async fn raw_after_an_ended_answer(client: &mut Client<Wire>) -> Result<Vec<Step>, Error> {
    end_after_one_step(client).await?;

    let mut replies = client.raw(&CALL).await?;

    Ok(read(&mut replies, 2).await)
}

fn linked(seq: u32, peer: &str) -> Vec<u8> {
    let attrs = [raw(1, &name(peer)), raw(2, &10_u32.to_ne_bytes())].concat();

    generic(GADGET, 0, seq, PEER, &attrs)
}

#[tokio::test]
async fn the_request_after_an_ended_raw_answer_is_sent_with_no_receive_before_it() {
    let wire = kernel([record(2, "a"), status(ERROR, 3, 0, None)]).into_transport();
    let mut client = Client::new(Ordered::from(wire));

    end_after_one_step(&mut client).await.unwrap();

    _ = client.call(&SetRequest::from(&device())).await;

    assert_eq!(
        client.transport().order,
        [Io::Send, Io::Recv, Io::Send, Io::Recv, Io::Send, Io::Recv]
    );
}

#[test_case(record(2, "late") ; "a family message")]
#[test_case(status(ERROR, 2, EINVAL, None) ; "an error message")]
#[test_case(status(DONE, 2, 0, None) ; "a done message")]
#[tokio::test]
async fn a_typed_call_skips_a_late_message_of_an_ended_raw_answer(
    late: Vec<u8>,
) -> Result<(), Error> {
    let mut client = kernel([
        record(2, "a"),
        late,
        [linked(3, "b"), status(ERROR, 3, 0, None)].concat(),
    ]);

    end_after_one_step(&mut client).await?;

    assert_eq!(
        client.call(&PeerDoRequest { peer: "b" }).await,
        Ok(PeerDo {
            peer: "b",
            speed: 10
        })
    );

    Ok(())
}

#[test_case(record(2, "late") ; "a family message")]
#[test_case(status(ERROR, 2, EINVAL, None) ; "an error message")]
#[test_case(status(DONE, 2, 0, None) ; "a done message")]
#[tokio::test]
async fn a_raw_request_skips_a_late_message_of_an_ended_raw_answer(late: Vec<u8>) {
    let mut client = kernel([
        record(2, "a"),
        late,
        [record(3, "b"), status(ERROR, 3, 0, None)].concat(),
    ]);

    assert_eq!(
        raw_after_an_ended_answer(&mut client).await,
        Ok(vec![peer("b"), Ok(Some(Seen::Ack))])
    );
}

#[tokio::test]
async fn ending_a_raw_answer_after_its_last_step_is_harmless() {
    let mut client = kernel([
        [record(2, "a"), status(ERROR, 2, 0, None)].concat(),
        status(ERROR, 3, 0, None),
    ]);

    client.family_id("gadget").await.unwrap();

    let mut replies = client.raw(&CALL).await.unwrap();

    read(&mut replies, 2).await;
    replies.end();

    assert_eq!(client.call(&SetRequest::from(&device())).await, Ok(()));
}

fn send<X: Send>(_: X) {}

#[test]
fn the_futures_of_raw_and_next_are_send() {
    send(async {
        let mut client = Client::new(Wire::default());

        let mut xs = client.raw(&request(REQUEST, &[])).await?;

        xs.next().await.map(drop)
    });
}
