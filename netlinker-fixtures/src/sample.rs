use crate::strict::{Get, Link, Mode};

pub fn device() -> Get<'static> {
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
