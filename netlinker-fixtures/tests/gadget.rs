use netlinker::{Attrs, Decode, Do, Dump, Encode, Error, Family, Request};
use netlinker_fixtures::{
    Port, attributes, device, encoded, lenient, raw,
    strict::{
        self, Get, GetDoRequest, GetDumpRequest, Mode, PeerDo, PeerDoRequest, PeerDump,
        PeerDumpRequest, SetRequest, Stat, StatRequest,
    },
    tuned,
};
use test_case::test_case;

fn counter() -> Stat {
    Stat {
        id: 1,
        mode: Mode::Idle,
        counter: 2,
    }
}

#[test]
fn the_family_carries_its_name_and_version() {
    assert_eq!(
        (
            <strict::Gadget as Family>::NAME,
            <lenient::Gadget as Family>::VERSION
        ),
        ("gadget", 2)
    );
}

fn link(peer: &[u8], speed: u32) -> Vec<u8> {
    [raw(1, peer), raw(2, &speed.to_ne_bytes())].concat()
}

fn hand_built_device() -> Vec<u8> {
    [
        raw(2, &7_u32.to_ne_bytes()),
        raw(3, b"eth0\0"),
        raw(4, &[2]),
        raw(5, &[]),
        raw(6, &443_u16.to_be_bytes()),
        raw(7, &(1_u64 << 40).to_ne_bytes()),
        raw(8, &(-3_i32).to_ne_bytes()),
        raw(9, &(1_u64 << 33).to_ne_bytes()),
        raw(10, &(-9_i32).to_ne_bytes()),
        raw(11, &[200]),
        raw(12, &(-1_i8).to_ne_bytes()),
        raw(13, &(-300_i16).to_ne_bytes()),
        raw(14, &i64::MIN.to_ne_bytes()),
        raw(15, &3_u32.to_ne_bytes()),
        raw(16, &[0xde, 0xad]),
        raw(17, &1_u32.to_ne_bytes()),
        raw(17, &2_u32.to_ne_bytes()),
        raw(18, b"a\0"),
        raw(18, b"b\0"),
        raw(0x8000 | 19, &link(b"up\0", 10)),
        raw(0x8000 | 20, &link(b"old\0", 1)),
    ]
    .concat()
}

#[test]
fn a_hand_built_reply_decodes_into_the_sample_record() {
    assert_eq!(Get::decode(&hand_built_device()), Ok(device()));
}

#[test]
fn the_sample_record_encodes_into_the_hand_built_reply() {
    assert_eq!(encoded(&device()), hand_built_device());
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

    assert_eq!(Get::decode(&encoded(&x)), Ok(x));
}

#[test]
fn an_enum_refuses_a_value_that_it_does_not_name() {
    let xs = [raw(2, &1_u32.to_ne_bytes()), raw(4, &[9]), raw(7, &[0; 8])];

    assert_eq!(
        Stat::decode(&xs.concat()),
        Err(Error::Refused {
            set: "device",
            attr: "mode",
            value: 9,
        })
    );
}

#[test]
fn the_pad_attribute_is_skipped() {
    let x = counter();
    let mut xs = attributes(&x);

    xs.insert(1, raw(1, &[]));

    assert_eq!(Stat::decode(&xs.concat()), Ok(x));
}

fn peer_up() -> Vec<u8> {
    netlinker_fixtures::one(1, |b, k| {
        netlinker::put_str(b, k, "up").expect("a short name")
    })
}

fn speed_5() -> Vec<u8> {
    raw(2, &5_u32.to_ne_bytes())
}

#[test]
fn a_do_reply_carries_the_peer_and_the_speed() {
    assert_eq!(
        PeerDo::decode(&[peer_up(), speed_5()].concat()),
        Ok(PeerDo {
            peer: "up",
            speed: 5
        })
    );
}

#[test]
fn a_dump_reply_carries_only_the_peer() {
    assert_eq!(PeerDump::decode(&peer_up()), Ok(PeerDump { peer: "up" }));
}

#[test]
fn the_speed_of_a_do_reply_is_unknown_in_a_dump_reply() {
    assert_eq!(
        PeerDump::decode(&[peer_up(), speed_5()].concat()),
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

#[test]
fn the_lenient_family_has_the_name_of_the_strict_family() {
    assert_eq!(
        <lenient::Gadget as Family>::NAME,
        <strict::Gadget as Family>::NAME
    );
}

#[test]
fn each_mode_gives_the_name_that_the_spec_writes() {
    assert_eq!(
        [Mode::Idle, Mode::Busy, Mode::Gone, Mode::OutOfService].map(Mode::name),
        ["idle", "busy", "gone", "out-of-service"]
    );
}

#[test]
fn a_lenient_enum_refuses_an_unknown_value() {
    assert!(lenient::Mode::try_from(4_u8).is_err());
}

#[test_case(Some(0), raw(2, &[1, 2]), "device.id: length 2, need 4" ; "a short u32")]
#[test_case(Some(0), raw(2, &[0; 8]), "device.id: length 8, need 4" ; "a long u32")]
#[test_case(None, raw(30, &[]), "device: unknown attribute 30" ; "an extra attribute")]
#[test_case(None, raw(7, &[0; 8]), "device.counter: more than once" ; "a duplicate")]
fn a_bad_attribute_is_an_error_that_names_it(at: Option<usize>, bad: Vec<u8>, message: &str) {
    let mut xs = attributes(&counter());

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
    let mut xs = attributes(&counter());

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
fn a_generic_do_decodes_its_reply() {
    let reply = encoded(&device());
    let mut fake = Fake::new(&[&reply]);

    assert_eq!(fake.r#do(&GetDoRequest { id: 7 }), Ok(device()));
}

#[test]
fn a_generic_do_sends_its_request() {
    let reply = encoded(&device());
    let mut fake = Fake::new(&[&reply]);

    fake.r#do(&GetDoRequest { id: 7 }).unwrap();

    assert_eq!(fake.sent, [sent(1, raw(2, &7_u32.to_ne_bytes()))]);
}

#[test]
fn a_generic_dump_decodes_each_reply() {
    let one = encoded(&device());
    let two = encoded(&Get { id: 8, ..device() });
    let mut fake = Fake::new(&[&one, &two]);

    assert_eq!(
        fake.dump(&GetDumpRequest { name: "eth0" }),
        Ok(vec![device(), Get { id: 8, ..device() }])
    );
}

#[test]
fn a_generic_dump_sends_its_request() {
    let mut fake = Fake::new(&[]);

    fake.dump(&GetDumpRequest { name: "eth0" }).unwrap();

    assert_eq!(
        fake.sent,
        [sent(
            1,
            netlinker_fixtures::one(3, |b, k| netlinker::put_str(b, k, "eth0").unwrap())
        )]
    );
}

#[test]
fn each_operation_sends_its_command_in_its_mode() {
    let stat = encoded(&counter());

    let link = encoded(&PeerDo {
        peer: "up",
        speed: 5,
    });

    let peer = encoded(&PeerDump { peer: "up" });
    let set = SetRequest::from(&device());
    let mut fake = Fake::new(&[&stat, &link, &[], &peer]);

    fake.r#do(&StatRequest { id: 1 }).unwrap();
    fake.r#do(&PeerDoRequest { peer: "up" }).unwrap();
    fake.r#do(&set).unwrap();
    fake.dump(&PeerDumpRequest).unwrap();

    assert_eq!(
        fake.sent,
        [
            sent(2, raw(2, &1_u32.to_ne_bytes())),
            sent(
                3,
                netlinker_fixtures::one(1, |b, k| netlinker::put_str(b, k, "up").unwrap()),
            ),
            sent(4, encoded(&set)),
            sent(3, vec![]),
        ]
    );
}

#[test]
fn a_lenient_request_keeps_the_command_of_its_operation() {
    assert_eq!(<lenient::StatRequest as Request>::COMMAND, 2);
}

#[test]
fn a_request_writes_its_fields_as_a_reply_would_carry_them() {
    let x = device();
    let wanted = [2, 4, 5, 6, 9, 10, 17, 18, 19];

    let expected: Vec<u8> = attributes(&x)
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
fn a_renamed_family_keeps_the_name_of_its_spec() {
    assert_eq!(<tuned::Widget as Family>::NAME, "gadget");
}

#[test]
fn the_settings_rename_retype_and_relax_the_fields() {
    let x = device();
    let bytes = encoded(&x);
    let tuned = tuned::Get::decode(&bytes).unwrap();

    assert_eq!(
        (tuned.port, tuned.count, tuned.name, tuned.link),
        (
            Port(443),
            x.counter,
            "eth0",
            tuned::Peer {
                peer: "up",
                speed: 10
            }
        )
    );
}

#[test]
fn a_renamed_record_decodes_the_attributes_of_its_set() {
    let bytes = encoded(&Stat {
        id: 1,
        mode: Mode::Gone,
        counter: 2,
    });

    assert_eq!(
        tuned::Status::decode(&bytes),
        Ok(tuned::Status {
            id: 1,
            mode: Mode::Gone,
            count: 2
        })
    );
}

#[test]
fn a_reply_attribute_stays_required_when_its_request_attribute_is_optional() {
    let mut xs = attributes(&device());

    xs.remove(1);

    assert_eq!(
        tuned::Get::decode(&xs.concat()),
        Err(Error::Missing {
            set: "device",
            attr: "name"
        })
    );
}

#[test]
fn an_absent_optional_request_attribute_is_not_written() {
    assert_eq!(encoded(&tuned::GetDumpRequest { name: None }), []);
}

#[test]
fn a_field_type_that_refuses_a_value_is_an_error_that_names_the_attribute() {
    let bytes = encoded(&Get {
        port: 0,
        ..device()
    });

    assert_eq!(
        tuned::Get::decode(&bytes),
        Err(Error::Refused {
            set: "device",
            attr: "port",
            value: 0,
        })
    );
}
