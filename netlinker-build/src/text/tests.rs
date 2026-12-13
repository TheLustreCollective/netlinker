mod errors;
mod kinds;
mod layout;
mod shapes;
mod thermostat;

use crate::{
    spec::Spec,
    text::{to_capture, to_text},
};
use insta::assert_snapshot;
use netlinker::{Client, Error, Record, Replay};
use netlinker_fixtures::{
    capture::{RECEIVED, SENT, capture},
    datagram::{DONE, DUMP, REQUEST, message},
    device,
    strict::{GadgetClient, GetDoRequest, PeerDump},
};
use proptest::prelude::*;
use test_case::test_case;

const GADGET: &str = include_str!("../../../netlinker-fixtures/gadget/gadget.yaml");
const ID: u16 = 0x1a;
const PORT: u32 = 0x4000_0001;

fn specs() -> Vec<Spec> {
    vec![GADGET.parse().unwrap()]
}

async fn record(
    kernel: Replay,
    f: impl AsyncFnOnce(&mut Client<Record<Replay, Vec<u8>>>) -> Result<(), Error>,
) -> Vec<u8> {
    let mut client = Client::new(Record::start(kernel, vec![]).await.unwrap());

    _ = f(&mut client).await;

    client.into_transport().finish().await.unwrap().1
}

async fn peers(client: &mut Client<Record<Replay, Vec<u8>>>) -> Result<(), Error> {
    let mut gadget = GadgetClient::new(client);

    let mut xs = gadget.peer_dump().await?;

    while xs.next().await.transpose().is_some() {}

    Ok(())
}

fn text(capture: &[u8]) -> String {
    to_text(capture, &specs()).unwrap()
}

#[tokio::test]
async fn a_call() {
    let mut kernel = Replay::default();

    kernel.family(ID).reply(&device()).unwrap();

    let x = record(kernel, async |c| {
        GadgetClient::new(c)
            .get(&GetDoRequest { id: 7 })
            .await
            .map(drop)
    })
    .await;

    assert_snapshot!(text(&x));
}

#[tokio::test]
async fn a_recorded_call_turns_back_into_its_bytes() {
    let mut kernel = Replay::default();

    kernel.family(ID).reply(&device()).unwrap();

    let x = record(kernel, async |c| {
        GadgetClient::new(c)
            .get(&GetDoRequest { id: 7 })
            .await
            .map(drop)
    })
    .await;

    assert_eq!(to_capture(&text(&x), &specs()).unwrap(), x);
}

#[tokio::test]
async fn a_dump_in_several_datagrams() {
    let mut kernel = Replay::default();

    kernel
        .family(ID)
        .dump(&[
            &[PeerDump { peer: "a" }, PeerDump { peer: "b" }],
            &[PeerDump { peer: "c" }],
        ])
        .unwrap();

    assert_snapshot!(text(&record(kernel, peers).await));
}

#[tokio::test]
async fn an_error_with_an_extended_ack_text() {
    let mut kernel = Replay::default();

    kernel.family(ID).error(22, Some("bad id"));

    let x = record(kernel, async |c| {
        GadgetClient::new(c)
            .get(&GetDoRequest { id: 7 })
            .await
            .map(drop)
    })
    .await;

    assert_snapshot!(text(&x));
}

#[tokio::test]
async fn an_interrupted_dump() {
    let mut kernel = Replay::default();

    kernel
        .family(ID)
        .interrupted(&[&[PeerDump { peer: "a" }]])
        .unwrap();

    assert_snapshot!(text(&record(kernel, peers).await));
}

fn generic(command: u8, flags: u16, attrs: &[u8]) -> Vec<u8> {
    message(ID, flags, 1, &[&[command, 2, 0, 0][..], attrs].concat())
}

fn attr(kind: u16, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len() + 4).unwrap();

    let mut x = [&len.to_ne_bytes()[..], &kind.to_ne_bytes(), payload].concat();

    x.resize(x.len().next_multiple_of(4), 0);

    x
}

fn nest(kind: u16, items: &[Vec<u8>]) -> Vec<u8> {
    attr(kind | 0x8000, &items.concat())
}

fn string(kind: u16, x: &str) -> Vec<u8> {
    attr(kind, &[x.as_bytes(), &[0]].concat())
}

fn peer(name: &str) -> Vec<u8> {
    string(1, name)
}

fn ported(mut x: Vec<u8>, port: u32) -> Vec<u8> {
    let mut at = 0;

    while let Some(len) = x.get(at..at + 4).and_then(|x| x.try_into().ok()) {
        if let Some(x) = x.get_mut(at + 12..at + 16) {
            x.copy_from_slice(&port.to_ne_bytes());
        }

        at += usize::try_from(u32::from_ne_bytes(len))
            .unwrap()
            .next_multiple_of(4)
            .max(16);
    }

    x
}

fn dump(datagrams: &[Vec<u8>]) -> Vec<u8> {
    let lookup = [
        (
            SENT,
            message(
                0x10,
                REQUEST,
                1,
                &[
                    3, 2, 0, 0, 11, 0, 2, 0, b'g', b'a', b'd', b'g', b'e', b't', 0, 0,
                ],
            ),
        ),
        (
            RECEIVED,
            ported(
                message(0x10, 0, 1, &[1, 2, 0, 0, 6, 0, 1, 0, 0x1a, 0, 0, 0]),
                PORT,
            ),
        ),
        (SENT, generic(3, REQUEST | DUMP, &[])),
    ];

    let replies = datagrams
        .iter()
        .map(|x| (RECEIVED, ported(x.clone(), PORT)));

    capture(&lookup.into_iter().chain(replies).collect::<Vec<_>>())
}

#[test]
fn an_event_in_a_dump() {
    let x = dump(&[
        [generic(5, 2, &[]), generic(3, 2, &peer("a"))].concat(),
        message(DONE, 2, 1, &[0; 4]),
    ]);

    assert_snapshot!(text(&x));
}

#[test]
fn a_capture_with_two_ports_gives_the_more_common_one_at_the_top() {
    let end = |port| (RECEIVED, ported(message(DONE, 2, 1, &[0; 4]), port));

    assert_snapshot!(text(&capture(&[end(9), end(7), end(7)])));
}

#[test]
fn an_attribute_that_the_spec_does_not_have() {
    let x = dump(&[
        generic(3, 2, &[&peer("a")[..], &[8, 0, 9, 0, 1, 2, 3, 4]].concat()),
        message(DONE, 2, 1, &[0; 4]),
    ]);

    assert_snapshot!(text(&x));
}

fn control(command: u8, flags: u16, seq: u32, attrs: &[Vec<u8>]) -> Vec<u8> {
    message(
        0x10,
        flags,
        seq,
        &[&[command, 2, 0, 0][..], &attrs.concat()].concat(),
    )
}

fn family_and_policy() -> Vec<u8> {
    let u32 = |kind, x: u32| attr(kind, &x.to_ne_bytes());
    let u64 = |kind, x: u64| attr(kind, &x.to_ne_bytes());
    let id = attr(1, &ID.to_ne_bytes());

    let op = |index, id, flags| nest(index, &[u32(1, id), u32(2, flags)]);

    let family = [
        string(2, "gadget"),
        id.clone(),
        u32(3, 2),
        u32(4, 0),
        u32(5, 20),
        nest(6, &[op(1, 1, 0b0_1110), op(2, 2, 0b1_0101)]),
        attr(7, &nest(1, &[string(1, "alerts"), u32(2, 0x2b)])),
    ];

    let policy = [
        id.clone(),
        nest(9, &[nest(1, &[u32(1, 0), u32(2, 1)])]),
        nest(
            8,
            &[nest(
                1,
                &[nest(3, &[u32(1, 4), u64(4, 1), u64(5, 0xffff_ffff)])],
            )],
        ),
    ];

    capture(&[
        (SENT, control(3, REQUEST, 1, &[string(2, "gadget")])),
        (RECEIVED, ported(control(1, 0, 1, &family), PORT)),
        (SENT, control(10, REQUEST | DUMP, 2, &[id])),
        (RECEIVED, ported(control(10, 2, 2, &policy), PORT)),
        (RECEIVED, ported(message(DONE, 2, 2, &[0; 4]), PORT)),
    ])
}

#[test]
fn the_control_family_shows_by_name_with_no_spec_from_the_caller() {
    assert_snapshot!(text(&family_and_policy()));
}

#[test]
fn the_control_family_turns_back_into_its_bytes() {
    let x = family_and_policy();

    assert_eq!(to_capture(&text(&x), &specs()).unwrap(), x);
}

#[test]
fn a_capture_with_no_spec() {
    let x = dump(&[generic(3, 2, &peer("a")), message(DONE, 2, 1, &[0; 4])]);

    assert_snapshot!(to_text::<crate::spec::Strict>(&x, &[]).unwrap());
}

const HEAD: &str = "netlinker-capture: 1\nfamilies:\n  gadget: 26\n";

fn error(body: &str) -> String {
    to_capture(&format!("{HEAD}{body}"), &specs())
        .unwrap_err()
        .to_string()
}

#[test]
fn a_text_that_is_no_yaml_is_a_parse_error() {
    assert_snapshot!(error("entries: ["), @"
    error: line 4 column 10: unclosed bracket '['
     --> <input>:4:10
      |
    2 | families:
    3 |   gadget: 26
    4 | entries: [
      |          ^ unclosed bracket '['
    ");
}

#[test]
fn a_text_without_the_format_line_is_an_error() {
    assert_snapshot!(to_capture(HEAD.replace("netlinker-capture: 1\n", "").as_str(), &specs()).unwrap_err(), @"the text does not start with `netlinker-capture: 1`");
}

#[test]
fn an_unknown_version_is_an_error() {
    assert_snapshot!(to_capture("netlinker-capture: 2\n", &specs()).unwrap_err(), @"version 2 of the capture text is unknown; this crate reads version 1");
}

#[test_case("entries:\n  - sent:\n      - { family: thing, seq: 1 }", "entry 1, message 1, `family`: no family `thing` in `families`" ; "an unknown family")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: fly, seq: 1 }", "entry 1, message 1, `command`: family `gadget` has no operation `fly` in this direction" ; "an unknown operation")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: [ { color: 1 } ] }", "entry 1, message 1, `attributes.color`: attribute set `device` has no attribute `color`" ; "an unknown attribute")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: [ { mode: fast } ] }", "entry 1, message 1, `attributes.mode`: definition `mode` has no entry `fast`" ; "an unknown entry")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, flags: [ loud ], seq: 1 }", "entry 1, message 1, `flags`: no flag `loud`" ; "an unknown flag")]
#[test_case("entries:\n  - sent:\n      - { family: 40, command: get, seq: 1 }", "entry 1, message 1, `command`: no spec of family `40` gives the name `get`" ; "a name with no spec")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: [ { unspec: 1 } ] }", "entry 1, message 1, `attributes.unspec`: the spec gives attribute `unspec` a kind that has no text form" ; "a kind with no text form")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: [ { level: 256 } ] }", "entry 1, message 1, `attributes.level`: 256 is out of range for u8" ; "a value out of range")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: { id: 1 } }", "entry 1, message 1, `attributes`: expected a list" ; "a broken layout")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get }", "entry 1, message 1, ``: no key `seq`" ; "a missing key")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, color: red }", "entry 1, message 1, ``: unknown key color" ; "an unknown key")]
#[test_case("entries:\n  - sent:\n      - abc", "entry 1, message 1, ``: `abc` is not bytes in hex" ; "a raw part that is no hex")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: [ { hash: \"{}\" } ] }", "entry 1, message 1, `attributes.hash`: 65536 bytes do not fit in 65535 bytes" ; "an attribute that is too long")]
#[test_case("entries:\n  - sent:\n      - { family: gadget, command: get, seq: 1, attributes: [ { name: \"a\\x00b\" } ] }", "entry 1, message 1, `attributes.name`: a zero byte at 1 inside the string" ; "a zero byte inside a string")]
#[test_case("entries:\n  - lost: []", "entry 1, ``: unknown key lost" ; "an unknown direction")]
fn a_wrong_text_is_an_error_at_its_place(body: &str, outcome: &str) {
    let body = body.replace("{}", &"00".repeat(65_532));

    assert_eq!(error(&body), outcome);
}

#[test]
fn a_capture_with_a_wrong_magic_is_an_error() {
    assert_snapshot!(to_text(b"NLCQ\x01", &specs()).unwrap_err(), @"the bytes are not a netlink capture");
}

#[test]
fn a_spec_that_does_not_resolve_is_an_error() {
    let spec: Spec = GADGET.replace("enum: mode", "enum: moods").parse().unwrap();

    assert_snapshot!(to_text(b"NLCP\x01", &[spec]).unwrap_err(), @"spec of family `gadget`: attribute `device.mode`: no definition `moods`");
}

fn attribute() -> impl Strategy<Value = Vec<u8>> {
    (
        0_u16..24,
        prop::collection::vec(any::<u8>(), 0..12),
        any::<bool>(),
    )
        .prop_map(|(kind, payload, nested)| {
            let len = u16::try_from(payload.len() + 4).unwrap_or(4);
            let kind = if nested { kind | 0x8000 } else { kind };

            let mut x = [&len.to_ne_bytes()[..], &kind.to_ne_bytes(), &payload].concat();

            x.resize(x.len().next_multiple_of(4), 0);

            x
        })
}

fn well_formed() -> impl Strategy<Value = Vec<u8>> {
    (
        prop::sample::select(vec![2_u16, 3, 0x10, ID, 0x30]),
        any::<u16>(),
        any::<u32>(),
        0_u8..7,
        prop::collection::vec(attribute(), 0..5),
        prop::sample::select(vec![0_u32, 7, 9]),
    )
        .prop_map(|(kind, flags, seq, command, attrs, port)| {
            ported(
                message(
                    kind,
                    flags,
                    seq,
                    &[&[command, 2, 0, 0][..], &attrs.concat()].concat(),
                ),
                port,
            )
        })
}

fn datagram() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        prop::collection::vec(well_formed(), 0..4).prop_map(|x| x.concat()),
        prop::collection::vec(any::<u8>(), 16..64),
    ]
}

fn captures() -> impl Strategy<Value = Vec<u8>> {
    (
        prop::collection::vec((any::<bool>(), datagram()), 0..6),
        prop::collection::vec(any::<u8>(), 0..4),
        any::<bool>(),
    )
        .prop_map(|(entries, tail, lookup)| {
            let entries: Vec<_> = entries
                .into_iter()
                .map(|(sent, x)| (if sent { SENT } else { RECEIVED }, x))
                .collect();

            let mut x = if lookup { dump(&[]) } else { capture(&[]) };

            x.extend(capture(&entries).get(5..).unwrap_or_default());

            if let Some(first) = tail.first() {
                x.push(1 + first % 2);
                x.extend(tail.get(1..).unwrap_or_default());
            }

            x
        })
}

proptest! {
    #[test]
    fn a_capture_turns_into_text_and_back_into_the_same_bytes(x in captures(), with in any::<bool>()) {
        let specs = if with { specs() } else { vec![] };

        let text = to_text(&x, &specs).unwrap();

        prop_assert_eq!(to_capture(&text, &specs).unwrap(), x);
    }

    #[test]
    fn the_text_of_the_writer_is_a_fixed_point(x in captures(), with in any::<bool>()) {
        let specs = if with { specs() } else { vec![] };

        let text = to_text(&x, &specs).unwrap();

        prop_assert_eq!(to_text(&to_capture(&text, &specs).unwrap(), &specs).unwrap(), text);
    }
}

#[test]
fn a_capture_past_the_node_limit_of_the_yaml_reader_turns_back_into_its_bytes() {
    let datagram = vec![generic(3, 2, &peer("a")); 100].concat();

    let x = dump(&[vec![datagram; 200], vec![message(DONE, 2, 1, &[0; 4])]].concat());

    assert_eq!(to_capture(&text(&x), &specs()).unwrap(), x);
}

const TREE: &str = "name: gadget
doc: A tree.
attribute-sets:
  - name: node
    attributes:
      - { name: child, type: nest, nested-attributes: node, value: 1 }
operations:
  list:
    - name: tree
      doc: A tree.
      value: 3
      attribute-set: node
      dump:
        reply:
          attributes: [child]
";

fn tree(levels: usize) -> Vec<u8> {
    let tree = (0..levels).fold(vec![], |x, _| nest(1, &[x]));

    dump(&[generic(3, 2, &tree)])
}

fn trees() -> Vec<Spec> {
    vec![TREE.parse().unwrap()]
}

#[test]
fn a_nest_below_ten_levels_stays_raw() {
    assert_snapshot!(to_text(&tree(11), &trees()).unwrap(), @r#"
    netlinker-capture: 1
    port: 1073741825
    families:
      nlctrl: 16
      gadget: 26
    entries:
      - sent:
          - family: nlctrl
            command: getfamily
            flags: [request]
            seq: 1
            attributes:
              - family-name: gadget
      - received:
          - family: nlctrl
            command: getfamily
            seq: 1
            attributes:
              - family-id: 26
      - sent:
          - family: gadget
            command: tree
            version: 2
            flags: [request, dump]
            seq: 1
      - received:
          - family: gadget
            command: tree
            version: 2
            flags: [multi]
            seq: 1
            attributes:
              - child:
                  - child:
                      - child:
                          - child:
                              - child:
                                  - child:
                                      - child:
                                          - child:
                                              - child:
                                                  - child: ["04000180"]
    "#);
}

#[test]
fn a_capture_that_nests_as_deep_as_netlink_permits_turns_back_into_its_bytes() {
    let x = tree(16_383);

    let text = to_text(&x, &trees()).unwrap();

    assert_eq!(to_capture(&text, &trees()).unwrap(), x);
}
