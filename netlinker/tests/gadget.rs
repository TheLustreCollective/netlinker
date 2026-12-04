pub mod strict {
    include!("fixtures/gadget.rs");
}

pub mod lenient {
    include!("fixtures/gadget_lenient.rs");
}

pub mod tuned {
    include!("fixtures/gadget_tuned.rs");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port(u16);

impl TryFrom<u16> for Port {
    type Error = u16;

    fn try_from(x: u16) -> Result<Self, u16> {
        match x {
            0 => Err(x),
            _ => Ok(Self(x)),
        }
    }
}

impl From<Port> for u16 {
    fn from(x: Port) -> Self {
        x.0
    }
}

#[path = "support/gadget.rs"]
mod support;

use netlinker::{Attrs, Decode, Do, Dump, Encode, Error, Family, Request};
use strict::{
    Get, GetDoRequest, GetDumpRequest, Link, Mode, PeerDo, PeerDoRequest, PeerDump,
    PeerDumpRequest, SetRequest, Stat, StatRequest,
};
use support::{get, raw, stat};
use test_case::test_case;

fn device() -> Get<'static> {
    Get {
        id: 7,
        name: "eth0",
        mode: Mode::Busy,
        online: true,
        port: 443,
        counter: 1 << 40,
        offset: -3,
        size: 1 << 33,
        delta: -9,
        level: 200,
        tilt: -1,
        skew: -300,
        drift: i64::MIN,
        caps: 3,
        hash: &[0xde, 0xad],
        addr: vec![1, 2],
        alias: vec!["a", "b"],
        link: Link {
            peer: "up",
            speed: 10,
        },
        history: vec![Link {
            peer: "old",
            speed: 1,
        }],
    }
}

#[test]
fn the_family_carries_its_name_and_version() {
    assert_eq!(<strict::Gadget as Family>::NAME, "gadget");
    assert_eq!(<lenient::Gadget as Family>::VERSION, 2);
}

#[test]
fn a_full_reply_decodes_into_its_record() {
    let x = device();

    assert_eq!(Get::decode(&get(&x).concat()), Ok(x));
}

#[test]
fn an_absent_flag_is_false_and_an_absent_list_is_empty() {
    let x = Get {
        online: false,
        addr: vec![],
        alias: vec![],
        history: vec![],
        ..device()
    };

    assert_eq!(Get::decode(&get(&x).concat()), Ok(x));
}

#[test]
fn an_enum_refuses_a_value_that_it_does_not_name() {
    let xs = [raw(2, &1_u32.to_ne_bytes()), raw(4, &[9]), raw(7, &[0; 8])];

    assert_eq!(
        Stat::decode(&xs.concat()),
        Err(Error::Refused {
            set: "device",
            attr: "mode"
        })
    );
}

#[test]
fn the_pad_attribute_is_skipped() {
    let x = Stat {
        id: 1,
        mode: Mode::Idle,
        counter: 2,
    };
    let mut xs = stat(&x);

    xs.insert(1, raw(1, &[]));

    assert_eq!(Stat::decode(&xs.concat()), Ok(x));
}

#[test]
fn do_and_dump_with_different_replies_get_one_record_each() {
    let peer = support::one(1, |b, k| netlinker::put_str(b, k, "up").unwrap());
    let speed = raw(2, &5_u32.to_ne_bytes());

    assert_eq!(
        PeerDo::decode(&[peer.clone(), speed.clone()].concat()),
        Ok(PeerDo {
            peer: "up",
            speed: 5
        })
    );
    assert_eq!(PeerDump::decode(&peer), Ok(PeerDump { peer: "up" }));
    assert_eq!(
        PeerDump::decode(&[peer, speed].concat()),
        Err(Error::Unknown {
            set: "link",
            kind: 2
        })
    );
}

#[test]
fn a_lenient_record_skips_an_unknown_attribute() {
    let x = lenient::Stat {
        id: 1,
        mode: lenient::Mode::Gone,
        counter: 2,
    };
    let xs = [
        raw(2, &1_u32.to_ne_bytes()),
        raw(99, &[1]),
        raw(4, &[3]),
        raw(7, &2_u64.to_ne_bytes()),
    ];

    assert_eq!(lenient::Stat::decode(&xs.concat()), Ok(x));
}

#[test_case(Some(0), raw(2, &[1, 2]), "device.id: length 2, need 4" ; "a short u32")]
#[test_case(Some(0), raw(2, &[0; 8]), "device.id: length 8, need 4" ; "a long u32")]
#[test_case(None, raw(30, &[]), "device: unknown attribute 30" ; "an extra attribute")]
#[test_case(None, raw(7, &[0; 8]), "device.counter: more than once" ; "a duplicate")]
fn a_bad_attribute_is_an_error_that_names_it(at: Option<usize>, bad: Vec<u8>, message: &str) {
    let mut xs = stat(&Stat {
        id: 1,
        mode: Mode::Idle,
        counter: 2,
    });

    match at.and_then(|i| xs.get_mut(i)) {
        Some(x) => *x = bad,
        None => xs.push(bad),
    }

    assert_eq!(
        Stat::decode(&xs.concat()).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_missing_attribute_is_an_error_that_names_it() {
    let mut xs = stat(&Stat {
        id: 1,
        mode: Mode::Idle,
        counter: 2,
    });

    xs.remove(2);

    assert_eq!(
        Stat::decode(&xs.concat()),
        Err(Error::Missing {
            set: "device",
            attr: "counter"
        })
    );
}

#[derive(Debug, PartialEq)]
struct Sent {
    family: &'static str,
    version: u8,
    command: u8,
    payload: Vec<u8>,
}

struct Fake<'r> {
    replies: Vec<&'r [u8]>,
    sent: Vec<Sent>,
}

impl<'r> Fake<'r> {
    fn new(replies: &[&'r [u8]]) -> Self {
        Self {
            replies: replies.to_vec(),
            sent: vec![],
        }
    }

    fn send<R: Request>(&mut self, request: &R) -> Result<(), Error> {
        let mut payload = vec![];

        request.encode(&mut payload)?;
        self.sent.push(Sent {
            family: R::Family::NAME,
            version: R::Family::VERSION,
            command: R::COMMAND,
            payload,
        });

        Ok(())
    }

    fn r#do<R: Do>(&mut self, request: &R) -> Result<R::Reply<'r>, Error> {
        self.send(request)?;

        R::Reply::decode(self.replies.remove(0))
    }

    fn dump<R: Dump>(&mut self, request: &R) -> Result<Vec<R::Reply<'r>>, Error> {
        self.send(request)?;

        self.replies.drain(..).map(R::Reply::decode).collect()
    }
}

fn sent(command: u8, payload: Vec<u8>) -> Sent {
    Sent {
        family: "gadget",
        version: 2,
        command,
        payload,
    }
}

#[test]
fn a_generic_do_sends_the_request_and_decodes_its_reply() {
    let reply = get(&device()).concat();
    let mut fake = Fake::new(&[&reply]);

    assert_eq!(fake.r#do(&GetDoRequest { id: 7 }), Ok(device()));
    assert_eq!(fake.sent, [sent(1, raw(2, &7_u32.to_ne_bytes()))]);
}

#[test]
fn a_generic_dump_sends_the_request_and_decodes_each_reply() {
    let one = get(&device()).concat();
    let two = get(&Get { id: 8, ..device() }).concat();
    let mut fake = Fake::new(&[&one, &two]);

    let replies = fake.dump(&GetDumpRequest { name: "eth0" });

    assert_eq!(replies, Ok(vec![device(), Get { id: 8, ..device() }]));
    assert_eq!(
        fake.sent,
        [sent(
            1,
            support::one(3, |b, k| netlinker::put_str(b, k, "eth0").unwrap())
        )]
    );
}

#[test]
fn each_operation_has_its_command_and_modes() {
    let stat = stat(&Stat {
        id: 1,
        mode: Mode::Idle,
        counter: 2,
    })
    .concat();
    let peer = support::one(1, |b, k| netlinker::put_str(b, k, "up").unwrap());
    let speed = raw(2, &5_u32.to_ne_bytes());
    let full = [peer.clone(), speed].concat();
    let mut fake = Fake::new(&[&stat, &full, &[]]);

    assert!(fake.r#do(&StatRequest { id: 1 }).is_ok());
    assert!(fake.r#do(&PeerDoRequest { peer: "up" }).is_ok());
    assert_eq!(fake.r#do(&SetRequest::from(&device())), Ok(()));

    let mut fake = Fake::new(&[&peer]);

    assert_eq!(
        fake.dump(&PeerDumpRequest),
        Ok(vec![PeerDump { peer: "up" }])
    );
    assert_eq!(fake.sent, [sent(3, vec![])]);
    assert_eq!(<lenient::StatRequest as Request>::COMMAND, 2);
}

#[test]
fn a_request_writes_its_fields_as_a_reply_would_carry_them() {
    let x = device();
    let wanted = [2, 4, 5, 6, 9, 10, 17, 18, 19];
    let expected: Vec<u8> = get(&x)
        .into_iter()
        .filter(|x| {
            Attrs::new("device", x)
                .next()
                .is_some_and(|x| x.is_ok_and(|x| wanted.contains(&x.kind())))
        })
        .collect::<Vec<_>>()
        .concat();
    let mut buf = vec![];

    SetRequest::from(&x).encode(&mut buf).unwrap();

    assert_eq!(buf, expected);
}

#[test]
fn a_reply_to_a_request_without_one_refuses_attributes() {
    assert_eq!(
        <() as Decode>::decode(&raw(4, &[])),
        Err(Error::Unknown {
            set: "no reply",
            kind: 4
        })
    );
}

#[test]
fn the_settings_rename_retype_and_relax_the_output() {
    let x = device();
    let bytes = get(&x).concat();
    let tuned = tuned::Get::decode(&bytes).unwrap();

    assert_eq!(<tuned::Widget as Family>::NAME, "gadget");
    assert_eq!((tuned.port, tuned.count), (Port(443), x.counter));
    assert_eq!(tuned.name, Some("eth0"));
    assert_eq!(
        tuned.link,
        tuned::Peer {
            peer: "up",
            speed: 10
        }
    );
    assert_eq!(
        tuned::Status::decode(
            &stat(&Stat {
                id: 1,
                mode: Mode::Gone,
                counter: 2
            })
            .concat()
        ),
        Ok(tuned::Status {
            id: 1,
            mode: Mode::Gone,
            count: 2
        })
    );
}

#[test]
fn an_optional_attribute_may_be_absent_in_a_reply_and_a_request() {
    let mut xs = get(&device());
    let mut buf = vec![];

    xs.remove(1);

    assert_eq!(tuned::Get::decode(&xs.concat()).map(|x| x.name), Ok(None));

    tuned::GetDumpRequest { name: None }
        .encode(&mut buf)
        .unwrap();

    assert_eq!(buf, []);
}

#[test]
fn a_field_type_that_refuses_a_value_is_an_error_that_names_the_attribute() {
    let bytes = get(&Get {
        port: 0,
        ..device()
    })
    .concat();

    assert_eq!(
        tuned::Get::decode(&bytes),
        Err(Error::Refused {
            set: "device",
            attr: "port"
        })
    );
}
