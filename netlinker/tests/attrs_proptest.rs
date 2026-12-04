use netlinker::{Attrs, Nest, put};
use proptest::{collection::vec, prelude::*};

fn attrs() -> impl Strategy<Value = Vec<(u16, Vec<u8>)>> {
    vec((0..0x3fff_u16, vec(any::<u8>(), 0..40)), 0..12)
}

fn write(xs: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut buf = vec![];

    for (kind, payload) in xs {
        put(&mut buf, *kind, payload).expect("a payload below 16 bits");
    }

    buf
}

fn read(buf: &[u8]) -> Vec<Result<(u16, Vec<u8>), netlinker::Error>> {
    Attrs::new("set", buf)
        .map(|x| x.map(|x| (x.kind(), x.bytes().to_vec())))
        .collect()
}

fn read_prefix(
    xs: &[(u16, Vec<u8>)],
    cut: prop::sample::Index,
) -> Vec<Result<(u16, Vec<u8>), netlinker::Error>> {
    let buf = write(xs);

    read(
        buf.get(..cut.index(buf.len() + 1))
            .expect("a cut inside the buffer"),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn the_walk_never_panics_and_an_error_is_last(xs in vec(any::<u8>(), 0..200)) {
        let items = read(&xs);

        prop_assert!(items.iter().rev().skip(1).all(Result::is_ok));
    }

    #[test]
    fn written_attributes_read_back_the_same(xs in attrs()) {
        let items: Vec<_> = read(&write(&xs)).into_iter().map(Result::unwrap).collect();

        prop_assert_eq!(items, xs);
    }

    #[test]
    fn each_prefix_of_a_valid_stream_has_an_error_only_at_the_end(xs in attrs(), cut in any::<prop::sample::Index>()) {
        let items = read_prefix(&xs, cut);

        prop_assert!(items.iter().rev().skip(1).all(Result::is_ok));
    }

    #[test]
    fn each_prefix_of_a_valid_stream_reads_a_prefix_of_the_attributes(xs in attrs(), cut in any::<prop::sample::Index>()) {
        let ok: Vec<_> = read_prefix(&xs, cut).into_iter().filter_map(Result::ok).collect();

        prop_assert_eq!(ok.as_slice(), xs.get(..ok.len()).unwrap());
    }

    #[test]
    fn a_nest_reads_back_its_body(xs in attrs(), kind in 0..0x3fff_u16) {
        let mut buf = vec![];

        let x = Nest::begin(&mut buf, kind);

        buf.extend_from_slice(&write(&xs));

        x.end(&mut buf).unwrap();

        let outer: Vec<_> = Attrs::new("outer", &buf).map(Result::unwrap).collect();
        let [outer] = outer.as_slice() else { panic!("one nest") };

        let inner: Vec<_> = outer
            .nested("inner")
            .map(|x| x.map(|x| (x.kind(), x.bytes().to_vec())).unwrap())
            .collect();

        prop_assert_eq!((outer.kind(), inner), (kind, xs));
    }

    #[test]
    fn integers_read_back_the_same(x in any::<u64>(), y in any::<i32>()) {
        let mut buf = vec![];

        put(&mut buf, 1, &x.to_be_bytes()).unwrap();
        netlinker::put_sint(&mut buf, 2, y.into()).unwrap();

        let xs: Vec<_> = Attrs::new("set", &buf).map(Result::unwrap).collect();
        let [a, b] = xs.as_slice() else { panic!("two attributes") };

        prop_assert_eq!((a.u64_be(), b.sint()), (Ok(x), Ok(i64::from(y))));
    }
}
