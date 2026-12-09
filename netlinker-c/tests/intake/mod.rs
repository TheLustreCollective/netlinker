use crate::{driver::reader, encode, message};
use insta::assert_snapshot;
use netlinker_fixtures::intake::{GetDumpRequest, Home, Owner, PutRequest, Shelf, State};
use std::{
    io::Write,
    process::{Command, Stdio},
};
use test_case::test_case;

const PUT: u8 = 1;
const GET: u8 = 2;
const PAD: u16 = 1;
const UID: u16 = 1;
const ID: u16 = 4;
const OWNER: u16 = 18;
const TAG: u16 = 19;
const ABOVE_MAX: u16 = 22;
const ABOVE_OWNER_MAX: u16 = 3;
const NESTED: u16 = 0x8000;
const HEADERS: usize = 20;
const NEST_HEADER: usize = 4;
const U32_ATTRIBUTE: usize = 8;

fn read(case: &str, command: u8, body: &[u8]) -> String {
    let mut x = Command::new(reader())
        .arg(case)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the driver runs");

    x.stdin
        .take()
        .expect("a pipe")
        .write_all(&message(0, command, body))
        .expect("the driver reads");

    let out = x.wait_with_output().expect("the driver ends");

    assert!(out.status.success(), "the driver knows `{case}`");

    String::from_utf8(out.stdout).expect("the driver writes text")
}

fn empty() -> PutRequest<'static> {
    PutRequest {
        small: None,
        half: None,
        id: None,
        size: None,
        delta: None,
        shift: None,
        offset: None,
        balance: None,
        count: None,
        change: None,
        port: None,
        addr: None,
        state: None,
        live: false,
        name: None,
        blob: None,
        owner: None,
        tag: vec![],
        label: vec![],
        shelf: vec![],
    }
}

fn full() -> PutRequest<'static> {
    PutRequest {
        small: Some(0xfe),
        half: Some(0xfedc),
        id: Some(0xfedc_ba98),
        size: Some(0xfedc_ba98_7654_3210),
        delta: Some(-2),
        shift: Some(-300),
        offset: Some(-70_000),
        balance: Some(-5_000_000_000),
        count: Some(1 << 40),
        change: Some(-7),
        port: Some(8080),
        addr: Some(0x0a00_0001),
        state: Some(State::Gone),
        live: true,
        name: Some("intake"),
        blob: Some(&[0, 1, 0xff]),
        owner: Some(Owner {
            uid: Some(1000),
            home: Some(Home {
                path: Some("/home/x"),
            }),
        }),
        tag: vec![5, 6, 7],
        label: vec!["a", "bc"],
        shelf: vec![
            Shelf {
                row: Some(1),
                slot: vec![10, 11],
            },
            Shelf {
                row: None,
                slot: vec![],
            },
        ],
    }
}

fn put(x: &PutRequest<'_>) -> String {
    read("put", PUT, &encode(x))
}

fn with(x: &PutRequest<'_>, kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut body = encode(x);

    netlinker::put(&mut body, kind, payload).expect("an attribute");
    body
}

#[test]
fn a_request_with_each_attribute_gives_each_value() {
    assert_snapshot!(put(&full()));
}

#[test]
fn a_request_with_no_attribute_gives_no_value() {
    assert_eq!(
        put(&empty()),
        "ok\ntag present=0:\nlabel present=0:\nshelf present=0:\n"
    );
}

#[test_case(&[], "tag present=0:" ; "no item")]
#[test_case(&[9], "tag present=1: 9" ; "one item")]
#[test_case(&[3, 1, 2, 3], "tag present=1: 3 1 2 3" ; "several items in their order")]
fn a_list_gives_its_items(tag: &[u32], line: &str) {
    let x = PutRequest {
        tag: tag.to_vec(),
        ..empty()
    };

    assert!(put(&x).lines().any(|x| x == line), "{line}");
}

#[test]
fn a_cursor_copied_after_two_items_gives_the_rest_in_a_later_call() {
    let x = GetDumpRequest {
        state: Some(State::Busy),
        tag: vec![1, 2, 3, 4, 5],
    };

    assert_eq!(
        read("dump", GET, &encode(&x)),
        "state present=1 1\ncall 1: 1 2\ncall 2: 3 4 5\n"
    );
}

#[test]
fn a_list_item_shorter_than_its_type_is_refused_at_its_offset() {
    let x = PutRequest {
        tag: vec![1],
        ..empty()
    };

    assert_eq!(
        read("put", PUT, &with(&x, TAG, &[1, 2])),
        "error -34 at 28\n"
    );
}

fn refused(at: usize, message: &str) -> String {
    format!("error -22 at {at}: {message}\n")
}

fn end(x: &PutRequest<'_>) -> usize {
    HEADERS + encode(x).len()
}

#[test]
fn an_attribute_above_the_max_is_refused_at_its_offset() {
    assert_eq!(
        read("put", PUT, &with(&full(), ABOVE_MAX, &[1, 2, 3, 4])),
        refused(end(&full()), "unknown attribute")
    );
}

#[test]
fn an_attribute_with_no_policy_entry_is_refused_at_its_offset() {
    assert_eq!(
        read("put", PUT, &with(&empty(), PAD, &[])),
        refused(end(&empty()), "unknown attribute")
    );
}

#[test]
fn a_scalar_with_the_nested_flag_is_refused_at_its_offset() {
    assert_eq!(
        read("put", PUT, &with(&empty(), ID | NESTED, &[1, 0, 0, 0])),
        refused(end(&empty()), "nested flag on a scalar attribute")
    );
}

#[test]
fn an_unknown_attribute_inside_a_nest_is_refused_at_its_offset() {
    let mut inner = vec![];

    netlinker::put(&mut inner, ABOVE_OWNER_MAX, &[1, 0, 0, 0]).expect("an attribute");

    let out = read("put", PUT, &with(&empty(), OWNER | NESTED, &inner));

    let line = refused(end(&empty()) + NEST_HEADER, "unknown attribute");

    assert!(out.contains(&line), "{out}");
}

#[test]
fn a_nest_with_the_nested_flag_is_accepted() {
    let out = read("put", PUT, &with(&empty(), OWNER | NESTED, &[]));

    assert!(out.contains("owner uid present=0 0\n"), "{out}");
}

fn twice(kind: u16) -> Vec<u8> {
    let mut body = vec![];

    for _ in 0..2 {
        netlinker::put(&mut body, kind, &[1, 0, 0, 0]).expect("an attribute");
    }

    body
}

#[test]
fn a_scalar_twice_is_refused_at_the_offset_of_the_second() {
    assert_eq!(
        read("put", PUT, &twice(ID)),
        refused(HEADERS + U32_ATTRIBUTE, "duplicate attribute")
    );
}

#[test]
fn a_list_item_twice_is_accepted() {
    let out = read("put", PUT, &twice(TAG));

    assert!(out.contains("tag present=1: 1 1\n"), "{out}");
}

#[test]
fn a_scalar_twice_inside_a_nest_is_refused_at_the_offset_of_the_second() {
    let out = read("put", PUT, &with(&empty(), OWNER | NESTED, &twice(UID)));

    let line = refused(HEADERS + NEST_HEADER + U32_ATTRIBUTE, "duplicate attribute");

    assert!(out.contains(&line), "{out}");
}
