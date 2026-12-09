use netlinker::{Client, Error, Place, Replies};
use netlinker_fixtures::{
    beacon::FlashRequest,
    datagram::{
        ACK, ACK_TLVS, CAPPED, CTRL, DONE, DUMP, DUMP_INTR, ERROR, Io, Ordered, REQUEST, Wire,
        generic, message,
    },
    device, flash,
    nlctrl::GetfamilyDumpRequest,
    peers, raw, step, steps,
    strict::{PeerDo, PeerDoRequest, PeerDumpRequest, SetRequest, StatRequest},
};
use test_case::test_case;

const GADGET: u16 = 0x20;
const BEACON: u16 = 0x21;
const ENOENT: i32 = 2;
const EINVAL: i32 = 22;
const EPERM: i32 = 1;

fn set() -> SetRequest<'static> {
    SetRequest::from(&device())
}

fn up() -> PeerDoRequest<'static> {
    PeerDoRequest { peer: "a" }
}

fn link(peer: &str) -> PeerDo<'_> {
    PeerDo { peer, speed: 10 }
}

fn name(x: &str) -> Vec<u8> {
    [x.as_bytes(), &[0]].concat()
}

fn record(seq: u32, peer: &str) -> Vec<u8> {
    record_flags(seq, peer, 0)
}

fn record_flags(seq: u32, peer: &str, flags: u16) -> Vec<u8> {
    generic(GADGET, flags, seq, &raw(1, &name(peer)))
}

fn linked(seq: u32, peer: &str) -> Vec<u8> {
    let attrs = [raw(1, &name(peer)), raw(2, &10_u32.to_ne_bytes())].concat();

    generic(GADGET, 0, seq, &attrs)
}

fn lookup(seq: u32, family: &str, id: u16) -> Vec<u8> {
    let attrs = [raw(2, &name(family)), raw(1, &id.to_ne_bytes())].concat();

    [generic(CTRL, 0, seq, &attrs), ack(seq)].concat()
}

fn ack(seq: u32) -> Vec<u8> {
    let request = message(GADGET, REQUEST | ACK, seq, &[]);

    message(
        ERROR,
        CAPPED,
        seq,
        &[&0_i32.to_ne_bytes()[..], &request].concat(),
    )
}

fn ext_ack(text: &str) -> Vec<u8> {
    [raw(2, &[0; 4]), raw(1, &name(text))].concat()
}

fn error(seq: u32, errno: i32, flags: u16, text: Option<&str>) -> Vec<u8> {
    let request = generic(GADGET, REQUEST | ACK, seq, &[8, 0, 1, 0, 7, 0, 0, 0]);

    let request = match flags & CAPPED {
        0 => &request,
        _ => request.get(..16).expect("a whole request header"),
    };

    let tlvs = text.map(ext_ack).unwrap_or_default();

    message(
        ERROR,
        flags,
        seq,
        &[&(-errno).to_ne_bytes()[..], request, &tlvs].concat(),
    )
}

fn done(seq: u32, status: i32, flags: u16, text: Option<&str>) -> Vec<u8> {
    let tlvs = text.map(ext_ack).unwrap_or_default();

    message(
        DONE,
        flags,
        seq,
        &[&status.to_ne_bytes()[..], &tlvs].concat(),
    )
}

fn kernel(xs: impl IntoIterator<Item = Vec<u8>>) -> Client<Wire> {
    Client::new(Wire {
        incoming: [lookup(1, "gadget", GADGET)]
            .into_iter()
            .chain(xs)
            .collect(),
        sent: vec![],
    })
}

fn header(datagram: &[u8]) -> (u16, u16, u32, [u8; 2]) {
    let x = |at: usize| datagram.get(at).copied().expect("whole headers");

    (
        u16::from_ne_bytes([x(4), x(5)]),
        u16::from_ne_bytes([x(6), x(7)]),
        u32::from_ne_bytes([x(8), x(9), x(10), x(11)]),
        [x(16), x(17)],
    )
}

#[tokio::test]
async fn an_ack_alone_answers_a_request_with_no_reply() {
    let mut client = kernel([ack(2)]);

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn an_ack_alone_is_a_missing_field_for_a_typed_reply() {
    let mut client = kernel([ack(2)]);

    assert_eq!(
        client.call(&up()).await,
        Err(Error::Missing {
            set: "link",
            attr: "peer",
        })
    );
}

#[tokio::test]
async fn a_reply_and_its_ack_share_one_datagram() {
    let mut client = kernel([[linked(2, "a"), ack(2)].concat()]);

    assert_eq!(client.call(&up()).await, Ok(link("a")));
}

#[tokio::test]
async fn an_ack_in_a_later_datagram_keeps_the_reply() {
    let mut client = kernel([linked(2, "a"), ack(2)]);

    assert_eq!(client.call(&up()).await, Ok(link("a")));
}

#[tokio::test]
async fn a_second_reply_to_a_do_is_unexpected() {
    let mut client = kernel([linked(2, "a"), linked(2, "b")]);

    assert_eq!(
        client.call(&up()).await,
        Err(Error::Unexpected { kind: GADGET })
    );
}

#[tokio::test]
async fn a_wrong_sequence_number_before_the_reply_is_refused_and_the_next_do_runs() {
    let mut client = kernel([
        [linked(9, "old"), linked(2, "a")].concat(),
        ack(2),
        [linked(3, "b"), ack(3)].concat(),
    ]);

    let refused = client.call(&up()).await.err();

    assert_eq!(
        (refused, client.call(&up()).await),
        (
            Some(Error::WrongSequence {
                seq: 9,
                expected: 2
            }),
            Ok(link("b"))
        )
    );
}

#[tokio::test]
async fn a_do_answered_only_by_a_wrong_sequence_number_is_refused() {
    let mut client = kernel([linked(9, "old")]);

    assert_eq!(
        client.call(&up()).await,
        Err(Error::WrongSequence {
            seq: 9,
            expected: 2
        })
    );
}

#[tokio::test]
async fn a_wrong_sequence_number_comes_before_a_kernel_error() {
    let mut client = kernel([[linked(9, "old"), error(2, EINVAL, 0, None)].concat()]);

    assert_eq!(
        client.call(&up()).await,
        Err(Error::WrongSequence {
            seq: 9,
            expected: 2
        })
    );
}

#[tokio::test]
async fn a_notification_between_the_request_and_the_reply_is_not_refused() {
    let mut client = kernel([[event(0, 0), linked(2, "a"), ack(2)].concat()]);

    assert_eq!(client.call(&up()).await, Ok(link("a")));
}

#[tokio::test]
async fn each_request_carries_family_flags_sequence_command_and_version() {
    let mut client = kernel([ack(2), done(3, 0, 0, None)]);

    client.call(&set()).await.unwrap();
    peers(&mut client).await.unwrap();

    let sent: Vec<_> = client.transport().sent.iter().map(|x| header(x)).collect();

    assert_eq!(
        sent,
        [
            (CTRL, REQUEST, 1, [3, 2]),
            (GADGET, REQUEST | ACK, 2, [4, 2]),
            (GADGET, REQUEST | DUMP, 3, [3, 2]),
        ]
    );
}

#[tokio::test]
async fn a_request_carries_its_payload_after_the_headers() {
    let mut client = kernel([error(2, EINVAL, 0, None)]);

    _ = client.call(&StatRequest { id: 7 }).await;

    assert_eq!(
        client.transport().sent.get(1).map(|x| x.get(20..)),
        Some(Some(&[8, 0, 2, 0, 7, 0, 0, 0][..]))
    );
}

#[tokio::test]
async fn the_lookup_runs_once_for_a_family() {
    let mut client = kernel([ack(2), ack(3)]);

    client.call(&set()).await.unwrap();
    client.call(&set()).await.unwrap();

    let sent: Vec<_> = client
        .transport()
        .sent
        .iter()
        .map(|x| header(x).0)
        .collect();

    assert_eq!(sent, [CTRL, GADGET, GADGET]);
}

#[tokio::test]
async fn the_lookup_asks_for_the_family_by_its_name() {
    let mut client = kernel([ack(2)]);

    client.call(&set()).await.unwrap();

    assert_eq!(
        client.transport().sent.first().map(|x| x.get(20..)),
        Some(Some(&raw(2, b"gadget\0")[..]))
    );
}

#[tokio::test]
async fn a_family_in_a_private_module_sends_its_command() {
    let mut client = kernel([ack(2), lookup(3, "beacon", BEACON), ack(4)]);

    client.call(&set()).await.unwrap();
    flash(&mut client, 1).await.unwrap();

    assert_eq!(
        client.transport().sent.last().map(|x| header(x).3),
        Some([1, 3])
    );
}

#[tokio::test]
async fn two_families_share_one_client() {
    let mut client = kernel([ack(2), lookup(3, "beacon", BEACON), ack(4), ack(5)]);

    client.call(&set()).await.unwrap();
    client.call(&FlashRequest { id: 1 }).await.unwrap();
    client.call(&set()).await.unwrap();

    let sent: Vec<_> = client
        .transport()
        .sent
        .iter()
        .map(|x| {
            let (family, _, _, command) = header(x);

            (family, command)
        })
        .collect();

    assert_eq!(
        sent,
        [
            (CTRL, [3, 2]),
            (GADGET, [4, 2]),
            (CTRL, [3, 2]),
            (BEACON, [1, 3]),
            (GADGET, [4, 2]),
        ]
    );
}

#[tokio::test]
async fn a_family_that_the_kernel_does_not_have_is_its_error() {
    let mut client = Client::new(Wire {
        incoming: [error(1, ENOENT, 0, None)].into(),
        sent: vec![],
    });

    assert_eq!(
        client.call(&set()).await,
        Err(Error::NoFamily { name: "gadget" })
    );
}

#[test_case(0, None, None ; "a bare status")]
#[test_case(ACK_TLVS, Some("no such zone"), Some("no such zone") ; "a text after the whole request")]
#[test_case(ACK_TLVS | CAPPED, Some("no such zone"), Some("no such zone") ; "a text after a capped request")]
#[test_case(CAPPED, Some("no such zone"), None ; "a text with no flag for it")]
#[test_case(ACK_TLVS, None, None ; "a flag with no text")]
#[tokio::test]
async fn a_kernel_error_carries_its_errno_and_its_text_when_it_came(
    flags: u16,
    text: Option<&str>,
    message: Option<&str>,
) {
    let mut client = kernel([error(2, EINVAL, flags, text)]);

    assert_eq!(
        client.call(&set()).await,
        Err(Error::Kernel {
            errno: EINVAL,
            message: message.map(str::to_owned),
            place: Place::ErrorMessage,
        })
    );
}

#[tokio::test]
async fn a_dump_reads_its_records_over_three_datagrams() {
    let mut client = kernel([
        [record(2, "a"), record(2, "b")].concat(),
        record(2, "c"),
        [record(2, "d"), done(2, 0, 0, None)].concat(),
    ]);

    assert_eq!(
        steps(&mut client, 6).await,
        Ok(vec![
            step("a"),
            step("b"),
            step("c"),
            step("d"),
            Ok(None),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_dump_that_ends_with_a_negative_status_is_a_kernel_error() {
    let mut client = kernel([[
        record(2, "a"),
        done(2, -EINVAL, ACK_TLVS, Some("bad filter")),
    ]
    .concat()]);

    assert_eq!(
        peers(&mut client).await,
        Err(Error::Kernel {
            errno: EINVAL,
            message: Some("bad filter".to_owned()),
            place: Place::DumpEnd,
        })
    );
}

#[tokio::test]
async fn an_error_message_ends_a_dump() {
    let mut client = kernel([error(2, EINVAL, 0, None)]);

    assert_eq!(
        peers(&mut client).await,
        Err(Error::Kernel {
            errno: EINVAL,
            message: None,
            place: Place::ErrorMessage,
        })
    );
}

#[tokio::test]
async fn an_error_at_the_end_of_a_dump_in_a_do_is_unexpected() {
    let mut client = kernel([done(2, -EINVAL, 0, None)]);

    assert_eq!(
        client.call(&set()).await,
        Err(Error::Unexpected { kind: DONE })
    );
}

fn lookup_answer(datagram: Vec<u8>) -> Client<Wire> {
    Client::new(Wire {
        incoming: [datagram].into(),
        sent: vec![],
    })
}

#[tokio::test]
async fn a_lookup_refused_in_an_error_message_is_a_kernel_error_there() {
    let mut client = lookup_answer(error(1, EPERM, 0, None));

    assert_eq!(
        client.family_id("gadget").await,
        Err(Error::Kernel {
            errno: EPERM,
            message: None,
            place: Place::ErrorMessage,
        })
    );
}

#[tokio::test]
async fn an_enoent_at_the_end_of_a_dump_in_a_lookup_is_unexpected_not_no_family() {
    let mut client = lookup_answer(done(1, -ENOENT, 0, None));

    assert_eq!(
        client.family_id("gadget").await,
        Err(Error::Unexpected { kind: DONE })
    );
}

#[test_case(done(2, -EINVAL, ACK_TLVS, Some("bad filter")) ; "at the end of the dump")]
#[test_case(error(2, EINVAL, 0, None) ; "in an error message")]
#[tokio::test]
async fn a_kernel_error_of_a_left_dump_is_drained_and_the_next_request_runs(end: Vec<u8>) {
    let mut client = kernel([record(2, "a"), end, ack(3)]);

    client
        .dump(&PeerDumpRequest)
        .await
        .expect("a sent dump")
        .next()
        .await
        .expect("a first record");

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn a_request_after_an_error_message_needs_no_drain() {
    let mut client = kernel([error(2, EINVAL, 0, None), ack(3)]);

    _ = peers(&mut client).await;

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn the_interrupted_flag_is_an_error_at_its_message() {
    let mut client = kernel([
        [
            record(2, "a"),
            record_flags(2, "b", DUMP_INTR),
            record(2, "c"),
        ]
        .concat(),
        done(2, 0, DUMP_INTR, None),
    ]);

    assert_eq!(
        steps(&mut client, 6).await,
        Ok(vec![
            step("a"),
            Err(Error::Interrupted),
            step("b"),
            step("c"),
            Err(Error::Interrupted),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_flagged_end_mark_with_an_errno_gives_the_flag_then_the_kernel_error() {
    let mut client = kernel([done(2, -EINVAL, DUMP_INTR, None)]);

    assert_eq!(
        steps(&mut client, 2).await,
        Ok(vec![
            Err(Error::Interrupted),
            Err(Error::Kernel {
                errno: EINVAL,
                message: None,
                place: Place::DumpEnd,
            })
        ])
    );
}

#[tokio::test]
async fn a_dump_of_only_flagged_messages_gives_the_flag_before_each() {
    let mut client = kernel([[
        record_flags(2, "a", DUMP_INTR),
        record_flags(2, "b", DUMP_INTR),
        done(2, 0, DUMP_INTR, None),
    ]
    .concat()]);

    assert_eq!(
        steps(&mut client, 6).await,
        Ok(vec![
            Err(Error::Interrupted),
            step("a"),
            Err(Error::Interrupted),
            step("b"),
            Err(Error::Interrupted),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_request_after_a_dump_left_at_the_flag_is_answered() {
    let mut client = kernel([
        [record(2, "a"), record_flags(2, "b", DUMP_INTR)].concat(),
        record(2, "c"),
        done(2, 0, DUMP_INTR, None),
        ack(3),
    ]);

    _ = peers(&mut client).await;

    assert_eq!(client.call(&set()).await, Ok(()));
}

const BEGIN: u8 = 5;

fn event(seq: u32, flags: u16) -> Vec<u8> {
    message(GADGET, flags, seq, &[BEGIN, 2, 0, 0])
}

fn event_with(seq: u32, attrs: &[u8]) -> Vec<u8> {
    message(
        GADGET,
        0,
        seq,
        &[[BEGIN, 2, 0, 0].as_slice(), attrs].concat(),
    )
}

#[test_case(vec![event(2, 0), [record(2, "a"), record(2, "b"), done(2, 0, 0, None)].concat()] ; "first in its own datagram")]
#[test_case(vec![[record(2, "a"), event(2, 0), record(2, "b"), done(2, 0, 0, None)].concat()] ; "in the middle")]
#[test_case(vec![[record(2, "a"), record(2, "b"), event(2, 0), done(2, 0, 0, None)].concat()] ; "before the end")]
#[test_case(vec![[event_with(2, &raw(9, &name("z"))), record(2, "a"), record(2, "b"), done(2, 0, 0, None)].concat()] ; "with attributes")]
#[tokio::test]
async fn a_dump_skips_an_event_message(datagrams: Vec<Vec<u8>>) {
    let mut client = kernel(datagrams);

    assert_eq!(
        peers(&mut client).await,
        Ok(vec!["a".to_owned(), "b".to_owned()])
    );
}

#[tokio::test]
async fn a_wrong_sequence_number_in_a_dump_is_refused_at_its_step_and_the_dump_reads_on() {
    let mut client = kernel([[
        record(2, "a"),
        record(9, "old"),
        record(2, "b"),
        done(2, 0, 0, None),
    ]
    .concat()]);

    assert_eq!(
        steps(&mut client, 4).await,
        Ok(vec![
            Ok(Some("a".to_owned())),
            Err(Error::WrongSequence {
                seq: 9,
                expected: 2
            }),
            Ok(Some("b".to_owned())),
            Ok(None),
        ])
    );
}

#[tokio::test]
async fn a_dump_skips_a_notification() {
    let mut client = kernel([[
        record(2, "a"),
        event(0, 0),
        record(2, "b"),
        done(2, 0, 0, None),
    ]
    .concat()]);

    assert_eq!(
        peers(&mut client).await,
        Ok(vec!["a".to_owned(), "b".to_owned()])
    );
}

#[tokio::test]
async fn a_left_dump_with_a_wrong_sequence_number_is_drained_and_the_next_request_runs() {
    let mut client = kernel([
        [record(2, "a"), record(9, "old")].concat(),
        done(2, 0, 0, None),
        ack(3),
    ]);

    client
        .dump(&PeerDumpRequest)
        .await
        .expect("a sent dump")
        .next()
        .await
        .expect("a first record");

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn a_dump_of_only_an_event_gives_no_record_and_no_error() {
    let mut client = kernel([event(2, 0), done(2, 0, 0, None)]);

    assert_eq!(peers(&mut client).await, Ok(vec![]));
}

#[tokio::test]
async fn the_interrupted_flag_on_an_event_message_is_an_error_at_its_message() {
    let mut client = kernel([[
        record(2, "a"),
        event(2, DUMP_INTR),
        record(2, "b"),
        done(2, 0, 0, None),
    ]
    .concat()]);

    assert_eq!(
        steps(&mut client, 4).await,
        Ok(vec![
            step("a"),
            Err(Error::Interrupted),
            step("b"),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn an_event_message_shorter_than_the_generic_header_is_an_error() {
    let mut client = kernel([[message(GADGET, 0, 2, &[BEGIN, 2]), done(2, 0, 0, None)].concat()]);

    assert_eq!(
        steps(&mut client, 2).await,
        Ok(vec![
            Err(truncated("generic netlink message", 4, 2)),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_family_with_no_event_decodes_each_command_as_a_record() {
    let attrs = [
        raw(1, &GADGET.to_ne_bytes()),
        raw(2, &name("gadget")),
        raw(3, &2_u32.to_ne_bytes()),
    ]
    .concat();

    let mut client = Client::new(Wire {
        incoming: [
            lookup(1, "nlctrl", CTRL),
            [
                message(CTRL, 0, 2, &[[BEGIN, 2, 0, 0].as_slice(), &attrs].concat()),
                done(2, 0, 0, None),
            ]
            .concat(),
        ]
        .into(),
        sent: vec![],
    });

    let mut xs = client.dump(&GetfamilyDumpRequest).await.unwrap();

    assert_eq!(
        xs.next().await.map(|x| x.map(|x| x.family_id)),
        Ok(Some(GADGET))
    );
}

const MULTI: u16 = 0x2;

#[tokio::test]
async fn a_call_takes_a_reply_with_an_event_command_as_its_reply() {
    let attrs = [raw(1, &name("a")), raw(2, &10_u32.to_ne_bytes())].concat();
    let mut client = kernel([[event_with(2, &attrs), ack(2)].concat()]);

    assert_eq!(client.call(&up()).await, Ok(link("a")));
}

#[tokio::test]
async fn a_dump_skips_an_event_message_with_the_multi_flag() {
    let mut client = kernel([[
        record_flags(2, "a", MULTI),
        event(2, MULTI),
        record_flags(2, "b", MULTI),
        done(2, 0, MULTI, None),
    ]
    .concat()]);

    assert_eq!(
        peers(&mut client).await,
        Ok(vec!["a".to_owned(), "b".to_owned()])
    );
}

#[tokio::test]
async fn a_left_dump_with_events_is_drained_before_the_next_request() {
    let mut client = kernel([
        [record_flags(2, "a", MULTI), event(2, MULTI)].concat(),
        [event(2, MULTI), record_flags(2, "b", MULTI)].concat(),
        done(2, 0, MULTI, None),
        ack(3),
    ]);

    client
        .dump(&PeerDumpRequest)
        .await
        .unwrap()
        .next()
        .await
        .unwrap();

    assert_eq!(client.call(&set()).await, Ok(()));
}

fn left() -> Client<Wire> {
    kernel([
        [record(2, "a"), record(2, "b")].concat(),
        [record(2, "c"), record_flags(2, "d", DUMP_INTR)].concat(),
        done(2, -EINVAL, 0, None),
        ack(3),
    ])
}

#[tokio::test]
async fn a_left_dump_is_drained_before_the_next_request() {
    let mut client = left();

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
async fn a_left_dump_is_read_to_its_end_before_the_next_request_is_sent() {
    let mut client = Client::new(Ordered::from(left().into_transport()));

    client
        .dump(&PeerDumpRequest)
        .await
        .unwrap()
        .next()
        .await
        .unwrap();

    client.call(&set()).await.unwrap();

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
async fn a_drain_reads_each_datagram_of_the_left_dump() {
    let mut client = left();

    client
        .dump(&PeerDumpRequest)
        .await
        .unwrap()
        .next()
        .await
        .unwrap();

    client.call(&set()).await.unwrap();

    assert!(client.transport().incoming.is_empty());
}

#[tokio::test]
async fn a_dump_that_ended_in_the_last_datagram_needs_no_drain() {
    let mut client = kernel([[record(2, "a"), done(2, 0, 0, None)].concat(), ack(3)]);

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
async fn a_dump_left_before_its_first_record_is_drained() {
    let mut client = kernel([done(2, 0, 0, None), ack(3)]);

    client.dump(&PeerDumpRequest).await.unwrap();

    assert_eq!(client.call(&set()).await, Ok(()));
}

#[tokio::test]
async fn a_transport_error_in_a_drain_reaches_the_caller() {
    let mut client = kernel([]);

    client.dump(&PeerDumpRequest).await.unwrap();

    assert!(matches!(
        client.call(&set()).await,
        Err(Error::Transport { .. })
    ));
}

fn truncated(set: &'static str, need: usize, have: usize) -> Error {
    Error::Truncated { set, need, have }
}

fn short_len() -> Vec<u8> {
    let mut x = record(2, "a");

    if let Some(x) = x.first_mut() {
        *x = 8;
    }

    x
}

fn header_only() -> Vec<u8> {
    record(2, "a").get(..20).expect("a record").to_vec()
}

#[test_case(header_only(), truncated("netlink message", 28, 20) ; "a length past the end")]
#[test_case(short_len(), truncated("netlink message", 16, 8) ; "a length shorter than the header")]
#[test_case([&record(2, "a")[..], &[1, 2, 3]].concat(), truncated("netlink message", 16, 3) ; "a tail shorter than a header")]
#[test_case(message(GADGET, 0, 2, &[1, 1]), truncated("generic netlink message", 4, 2) ; "a short generic header")]
#[test_case(message(ERROR, 0, 2, &[0, 0]), truncated("kernel status", 4, 2) ; "a short status")]
#[test_case(message(ERROR, ACK_TLVS, 2, &(-EINVAL).to_ne_bytes()), truncated("kernel status", 20, 4) ; "attributes with no request header")]
#[test_case(message(ERROR, ACK_TLVS, 2, &[&(-EINVAL).to_ne_bytes()[..], &[0; 4]].concat()), truncated("kernel status", 20, 8) ; "attributes with a short request header")]
#[test_case(message(ERROR, ACK_TLVS, 2, &[&(-EINVAL).to_ne_bytes()[..], &u32::MAX.to_ne_bytes(), &[0; 12]].concat()), truncated("kernel status", usize::try_from(u32::MAX).unwrap().saturating_add(4), 20) ; "attributes after a request length past the end")]
#[test_case(message(DONE, 0, 2, &0_i32.to_ne_bytes()), Error::Unexpected { kind: DONE } ; "the end of a dump")]
#[tokio::test]
async fn a_malformed_answer_to_a_do_is_an_error(datagram: Vec<u8>, e: Error) {
    let mut client = kernel([datagram]);

    assert_eq!(client.call(&up()).await, Err(e));
}

#[tokio::test]
async fn a_malformed_part_of_a_dump_is_an_error_at_that_part() {
    let mut client = kernel([
        [message(GADGET, 0, 2, &[1]), record(2, "a")].concat(),
        [message(0x30, 0, 2, &[]), record(2, "b")].concat(),
        [short_len(), record(2, "lost")].concat(),
        [
            message(GADGET, 0, 2, &[1, 1, 0, 0, 1, 0]),
            done(2, 0, 0, None),
        ]
        .concat(),
    ]);

    assert_eq!(
        steps(&mut client, 7).await,
        Ok(vec![
            Err(truncated("generic netlink message", 4, 1)),
            step("a"),
            Err(Error::Unexpected { kind: 0x30 }),
            step("b"),
            Err(truncated("netlink message", 16, 8)),
            Err(truncated("link", 4, 2)),
            Ok(None)
        ])
    );
}

#[tokio::test]
async fn a_malformed_header_in_a_drain_reaches_the_caller() {
    let mut client = kernel([[record(2, "a"), vec![1, 2, 3]].concat()]);

    client
        .dump(&PeerDumpRequest)
        .await
        .unwrap()
        .next()
        .await
        .unwrap();

    assert_eq!(
        client.call(&set()).await,
        Err(truncated("netlink message", 16, 3))
    );
}

fn send<X: Send>(_: X) {}

#[test]
fn the_futures_of_call_and_next_are_send() {
    send(async {
        let mut client = Client::new(Wire::default());

        client.call(&set()).await?;

        let mut xs: Replies<'_, Wire, PeerDumpRequest> = client.dump(&PeerDumpRequest).await?;

        xs.next().await.map(drop)
    });
}
