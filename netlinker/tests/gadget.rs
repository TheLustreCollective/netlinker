pub mod strict {
    include!("fixtures/gadget.rs");
}

pub mod lenient {
    include!("fixtures/gadget_lenient.rs");
}

#[path = "support/gadget.rs"]
mod support;

use netlinker::{Decode, Error, Family};
use netlinker_build::{Builder, Unknown, configure, spec::Spec};
use std::{env, fs, path::Path};
use strict::{Get, Link, Mode, PeerDo, PeerDump, Stat};
use support::{get, raw, stat};
use test_case::test_case;

#[test_case(configure(), "gadget.rs" ; "strict")]
#[test_case(configure().operations(["stat"]).unknown_attributes(Unknown::Ignore), "gadget_lenient.rs" ; "lenient")]
fn the_committed_output_matches_the_generator(builder: Builder, file: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let spec: Spec = fs::read_to_string(dir.join("gadget.yaml"))
        .expect("the fixture spec")
        .parse()
        .expect("a valid fixture spec");
    let fresh = builder.generate(&spec).expect("output for the fixture");
    let path = dir.join(file);

    if env::var_os("NETLINKER_REFRESH").is_some() {
        fs::write(&path, &fresh).expect("a writable fixture");
    }

    assert!(
        fs::read_to_string(&path).is_ok_and(|x| x == fresh),
        "{} is stale: run `NETLINKER_REFRESH=1 cargo nextest run -p netlinker --test gadget`",
        path.display()
    );
}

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
