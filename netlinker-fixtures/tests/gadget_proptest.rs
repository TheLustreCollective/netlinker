use netlinker::{Decode, Error, put_str};
use netlinker_fixtures::{
    attributes, encoded, lenient, one, raw,
    strict::{
        Get, GetDoRequest, GetDumpRequest, Link, Mode, PeerDo, PeerDoRequest, PeerDump,
        PeerDumpRequest, SetRequest, Stat, StatRequest,
    },
    tuned,
};
use proptest::{collection::vec, prelude::*};

fn header(x: &[u8]) -> [u16; 2] {
    let [l0, l1, t0, t1, ..] = *x else {
        return [0, 0];
    };

    [u16::from_ne_bytes([l0, l1]), u16::from_ne_bytes([t0, t1])]
}

fn kind(x: &[u8]) -> u16 {
    header(x)[1] & 0x3fff
}

fn length(x: &[u8]) -> usize {
    usize::from(header(x)[0])
}

fn text() -> impl Strategy<Value = String> {
    "[a-z\\x00é]{0,8}"
}

fn device() -> impl Strategy<Value = Vec<Vec<u8>>> {
    (
        (
            any::<u32>(),
            text(),
            1..=3_u8,
            any::<bool>(),
            any::<u16>(),
            any::<u64>(),
            any::<i32>(),
            any::<u64>(),
            any::<i64>(),
        ),
        (
            any::<u8>(),
            any::<i8>(),
            any::<i16>(),
            any::<i64>(),
            any::<u32>(),
            vec(any::<u8>(), 0..9),
            vec(any::<u32>(), 0..3),
            vec(text(), 0..3),
            (text(), any::<u32>()),
            vec((text(), any::<u32>()), 0..3),
        ),
    )
        .prop_map(
            |(
                (id, name, mode, online, port, counter, offset, size, delta),
                (level, tilt, skew, drift, caps, hash, addr, alias, link, history),
            )| {
                attributes(&Get {
                    id,
                    name: &name,
                    mode: Mode::try_from(mode).expect("a mode from 1 to 3"),
                    online,
                    port,
                    counter,
                    offset,
                    size,
                    delta,
                    level,
                    tilt,
                    skew,
                    drift,
                    caps,
                    hash: &hash,
                    addr,
                    alias: alias.iter().map(String::as_str).collect(),
                    link: Link {
                        peer: &link.0,
                        speed: link.1,
                    },
                    history: history
                        .iter()
                        .map(|(peer, speed)| Link {
                            peer,
                            speed: *speed,
                        })
                        .collect(),
                })
            },
        )
}

fn counter() -> impl Strategy<Value = Vec<Vec<u8>>> {
    (any::<u32>(), 1..=3_u8, any::<u64>()).prop_map(|(id, mode, counter)| {
        attributes(&Stat {
            id,
            mode: Mode::try_from(mode).expect("a mode from 1 to 3"),
            counter,
        })
    })
}

const SINGLE: [(u16, &str, Option<usize>); 15] = [
    (2, "id", Some(4)),
    (3, "name", None),
    (4, "mode", Some(1)),
    (5, "online", Some(0)),
    (6, "port", Some(2)),
    (7, "counter", Some(8)),
    (8, "offset", Some(4)),
    (9, "size", None),
    (10, "delta", None),
    (11, "level", Some(1)),
    (12, "tilt", Some(1)),
    (13, "skew", Some(2)),
    (14, "drift", Some(8)),
    (15, "caps", Some(4)),
    (19, "link", None),
];

fn inserted(xs: &[Vec<u8>], at: usize, x: Vec<u8>) -> Vec<u8> {
    let mut ys = xs.to_vec();

    ys.insert(at, x);

    ys.concat()
}

fn regroup(shuffled: &[Vec<u8>], original: &[Vec<u8>]) -> Vec<Vec<u8>> {
    shuffled
        .iter()
        .enumerate()
        .map(|(p, x)| {
            let k = kind(x);
            let n = shuffled.iter().take(p).filter(|y| kind(y) == k).count();

            original
                .iter()
                .filter(|y| kind(y) == k)
                .nth(n)
                .cloned()
                .expect("as many of each kind as the original")
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_000))]

    #[test]
    fn arbitrary_bytes_never_panic(xs in vec(any::<u8>(), 0..160)) {
        _ = Get::decode(&xs);
        _ = Link::decode(&xs);
        _ = Stat::decode(&xs);
        _ = PeerDo::decode(&xs);
        _ = PeerDump::decode(&xs);
        _ = lenient::Stat::decode(&xs);
    }

    #[test]
    fn a_record_encodes_back_to_its_attributes(xs in device()) {
        let payload = xs.concat();
        let x = Get::decode(&payload).unwrap();

        prop_assert_eq!(attributes(&x), xs);
    }

    #[test]
    fn each_reply_record_decodes_to_what_it_encodes(
        xs in device(),
        id in any::<u32>(),
        mode in 1..=3_u8,
        counter in any::<u64>(),
        peer in text(),
        speed in any::<u32>(),
    ) {
        let payload = xs.concat();
        let get = Get::decode(&payload).unwrap();
        let tuned = tuned::Get::decode(&payload);

        prop_assume!(tuned.is_ok());

        let tuned = tuned.unwrap();
        let mode = Mode::try_from(mode).expect("a mode from 1 to 3");
        let stat = Stat { id, mode, counter };
        let status = tuned::Status { id, mode, count: counter };
        let link = Link { peer: &peer, speed };
        let lenient = lenient::Stat { id, mode: lenient::Mode::try_from(u8::from(mode)).expect("the same modes"), counter };

        let peer_do = PeerDo { peer: &peer, speed };
        let peer_dump = PeerDump { peer: &peer };

        let bytes = [
            encoded(&get),
            encoded(&tuned),
            encoded(&stat),
            encoded(&status),
            encoded(&lenient),
            encoded(&link),
            encoded(&tuned.link),
            encoded(&peer_do),
            encoded(&peer_dump),
        ];

        let [a, b, c, d, e, f, g, h, i] = &bytes;

        prop_assert_eq!(
            (
                Get::decode(a),
                tuned::Get::decode(b),
                Stat::decode(c),
                tuned::Status::decode(d),
                lenient::Stat::decode(e),
                Link::decode(f),
                tuned::Peer::decode(g),
                PeerDo::decode(h),
                PeerDump::decode(i),
            ),
            (
                Ok(get.clone()),
                Ok(tuned.clone()),
                Ok(stat),
                Ok(status),
                Ok(lenient),
                Ok(link.clone()),
                Ok(tuned.link.clone()),
                Ok(peer_do.clone()),
                Ok(peer_dump.clone()),
            )
        );
    }

    #[test]
    fn the_order_of_attributes_does_not_change_the_record(
        (xs, shuffled) in device().prop_flat_map(|xs| (Just(xs.clone()), Just(xs).prop_shuffle()))
    ) {
        let (a, b) = (regroup(&shuffled, &xs).concat(), xs.concat());

        prop_assert_eq!(Get::decode(&a), Get::decode(&b));
    }

    #[test]
    fn each_prefix_decodes_its_whole_attributes_or_is_an_error(xs in device(), cut in any::<prop::sample::Index>()) {
        let payload = xs.concat();
        let cut = cut.index(payload.len() + 1);
        let prefix = payload.get(..cut).unwrap_or_default();

        let mut start = 0;
        let mut whole = 0;
        let mut inside = false;

        for x in &xs {
            let end = start + length(x);

            if end <= cut {
                whole += 1;
            } else {
                inside |= start < cut;
            }

            start += x.len();
        }

        let result = Get::decode(prefix);
        let complete = xs.get(..whole).unwrap_or_default().concat();

        let holds = match inside {
            true => matches!(result, Err(Error::Truncated { set: "device", .. })),
            false => result == Get::decode(&complete),
        };

        prop_assert!(holds, "{result:?}");
    }

    #[test]
    fn an_unknown_attribute_is_an_error_in_a_strict_record(
        xs in counter(),
        at in 0..=3_usize,
        extra in 21..=0x3fff_u16,
        payload in vec(any::<u8>(), 0..9),
    ) {
        let with = inserted(&xs, at, raw(extra, &payload));

        prop_assert_eq!(Stat::decode(&with), Err(Error::Unknown { set: "device", kind: extra }));
    }

    #[test]
    fn an_unknown_attribute_is_skipped_in_a_lenient_record(
        xs in counter(),
        at in 0..=3_usize,
        extra in 21..=0x3fff_u16,
        payload in vec(any::<u8>(), 0..9),
    ) {
        let with = inserted(&xs, at, raw(extra, &payload));

        prop_assert_eq!(lenient::Stat::decode(&with), lenient::Stat::decode(&xs.concat()));
    }

    #[test]
    fn a_wrong_length_is_an_error_that_names_the_attribute(
        xs in device(),
        which in any::<prop::sample::Index>(),
        have in 0..12_usize,
    ) {
        let fixed: Vec<_> = SINGLE.iter().filter_map(|(k, a, w)| w.map(|w| (*k, *a, w))).collect();
        let (k, attr, need) = *which.get(&fixed);

        prop_assume!(have != need && xs.iter().any(|x| kind(x) == k));

        let ys: Vec<_> = xs
            .iter()
            .map(|x| match kind(x) == k {
                true => raw(k, &vec![0; have]),
                false => x.clone(),
            })
            .collect();

        let payload = ys.concat();

        prop_assert_eq!(Get::decode(&payload), Err(Error::Length { set: "device", attr, need, have }));
    }

    #[test]
    fn a_missing_attribute_is_an_error_that_names_it(xs in device(), which in any::<prop::sample::Index>()) {
        let (k, attr, _) = *which.get(&SINGLE);

        prop_assume!(k != 5);

        let ys: Vec<_> = xs.iter().filter(|x| kind(x) != k).cloned().collect();

        let payload = ys.concat();

        prop_assert_eq!(Get::decode(&payload), Err(Error::Missing { set: "device", attr }));
    }

    #[test]
    fn a_duplicate_attribute_is_an_error_that_names_it(
        xs in device(),
        which in any::<prop::sample::Index>(),
        at in any::<prop::sample::Index>(),
    ) {
        let (k, attr, _) = *which.get(&SINGLE);
        let mut ys = xs.clone();
        let copy = xs.iter().find(|x| kind(x) == k).cloned();

        prop_assume!(copy.is_some());

        ys.insert(at.index(ys.len() + 1), copy.unwrap_or_default());

        let payload = ys.concat();

        prop_assert_eq!(Get::decode(&payload), Err(Error::Duplicate { set: "device", attr }));
    }

    #[test]
    fn a_request_writes_its_fields_as_a_reply_carries_them(xs in device()) {
        let payload = xs.concat();
        let x = Get::decode(&payload).unwrap();
        let wanted = [2, 4, 5, 6, 9, 10, 17, 18, 19];
        let expected: Vec<_> = xs.into_iter().filter(|x| wanted.contains(&kind(x))).collect();

        prop_assert_eq!(encoded(&SetRequest::from(&x)), expected.concat());
    }

    #[test]
    fn a_request_with_one_attribute_writes_only_that_attribute(
        id in any::<u32>(),
        name in text(),
        some in any::<bool>(),
    ) {
        let id_attr = raw(2, &id.to_ne_bytes());
        let name_attr = |kind| one(kind, |b, k| put_str(b, k, &name).expect("a short name"));

        prop_assert_eq!(
            [
                encoded(&GetDoRequest { id }),
                encoded(&StatRequest { id }),
                encoded(&lenient::StatRequest { id }),
                encoded(&GetDumpRequest { name: &name }),
                encoded(&tuned::GetDumpRequest { name: some.then_some(name.as_str()) }),
                encoded(&PeerDoRequest { peer: &name }),
                encoded(&PeerDumpRequest),
            ],
            [
                id_attr.clone(),
                id_attr.clone(),
                id_attr,
                name_attr(3),
                match some {
                    true => name_attr(3),
                    false => vec![],
                },
                name_attr(1),
                vec![],
            ]
        );
    }
}
