pub enum Gadget {}
impl ::netlinker::Family for Gadget {
    const NAME: &'static str = "gadget";
    const VERSION: u8 = 2;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Idle,
    Busy,
    Gone,
}
impl ::core::convert::TryFrom<u8> for Mode {
    type Error = u8;
    fn try_from(x: u8) -> ::core::result::Result<Self, u8> {
        match x {
            1 => ::core::result::Result::Ok(Self::Idle),
            2 => ::core::result::Result::Ok(Self::Busy),
            3 => ::core::result::Result::Ok(Self::Gone),
            x => ::core::result::Result::Err(x),
        }
    }
}
impl ::core::convert::From<Mode> for u8 {
    fn from(x: Mode) -> Self {
        match x {
            Mode::Idle => 1,
            Mode::Busy => 2,
            Mode::Gone => 3,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Get<'a> {
    pub id: u32,
    pub name: &'a str,
    pub mode: Mode,
    pub online: bool,
    pub port: u16,
    pub counter: u64,
    pub offset: i32,
    pub size: u64,
    pub delta: i64,
    pub level: u8,
    pub tilt: i8,
    pub skew: i16,
    pub drift: i64,
    pub caps: u32,
    pub hash: &'a [u8],
    pub addr: ::std::vec::Vec<u32>,
    pub alias: ::std::vec::Vec<&'a str>,
    pub link: Link<'a>,
    pub history: ::std::vec::Vec<Link<'a>>,
}
impl<'a> ::netlinker::Decode<'a> for Get<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("device", "id");
        let mut name = ::netlinker::Slot::new("device", "name");
        let mut mode = ::netlinker::Slot::new("device", "mode");
        let mut online = ::netlinker::Slot::new("device", "online");
        let mut port = ::netlinker::Slot::new("device", "port");
        let mut counter = ::netlinker::Slot::new("device", "counter");
        let mut offset = ::netlinker::Slot::new("device", "offset");
        let mut size = ::netlinker::Slot::new("device", "size");
        let mut delta = ::netlinker::Slot::new("device", "delta");
        let mut level = ::netlinker::Slot::new("device", "level");
        let mut tilt = ::netlinker::Slot::new("device", "tilt");
        let mut skew = ::netlinker::Slot::new("device", "skew");
        let mut drift = ::netlinker::Slot::new("device", "drift");
        let mut caps = ::netlinker::Slot::new("device", "caps");
        let mut hash = ::netlinker::Slot::new("device", "hash");
        let mut addr = ::netlinker::List::new("device", "addr");
        let mut alias = ::netlinker::List::new("device", "alias");
        let mut link = ::netlinker::Slot::new("device", "link");
        let mut history = ::netlinker::List::new("device", "history");
        for attr in ::netlinker::Attrs::new("device", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                3 => name.put(attr.str())?,
                4 => mode.put(attr.u8().and_then(::netlinker::convert))?,
                5 => online.put(attr.flag())?,
                6 => port.put(attr.u16_be())?,
                7 => counter.put(attr.u64())?,
                8 => offset.put(attr.i32())?,
                9 => size.put(attr.uint())?,
                10 => delta.put(attr.sint())?,
                11 => level.put(attr.u8())?,
                12 => tilt.put(attr.i8())?,
                13 => skew.put(attr.i16())?,
                14 => drift.put(attr.i64())?,
                15 => caps.put(attr.u32())?,
                16 => hash.set(attr.bytes())?,
                17 => addr.put(attr.u32())?,
                18 => alias.put(attr.str())?,
                19 => link.set(<Link as ::netlinker::Decode>::decode(attr.bytes())?)?,
                20 => history.set(<Link as ::netlinker::Decode>::decode(attr.bytes())?),
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "device",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            name: name.required()?,
            mode: mode.required()?,
            online: online.present(),
            port: port.required()?,
            counter: counter.required()?,
            offset: offset.required()?,
            size: size.required()?,
            delta: delta.required()?,
            level: level.required()?,
            tilt: tilt.required()?,
            skew: skew.required()?,
            drift: drift.required()?,
            caps: caps.required()?,
            hash: hash.required()?,
            addr: addr.into_vec(),
            alias: alias.into_vec(),
            link: link.required()?,
            history: history.into_vec(),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Link<'a> {
    pub peer: &'a str,
    pub speed: u32,
}
impl<'a> ::netlinker::Decode<'a> for Link<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut peer = ::netlinker::Slot::new("link", "peer");
        let mut speed = ::netlinker::Slot::new("link", "speed");
        for attr in ::netlinker::Attrs::new("link", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => peer.put(attr.str())?,
                2 => speed.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "link",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            peer: peer.required()?,
            speed: speed.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub id: u32,
    pub mode: Mode,
    pub counter: u64,
}
impl<'a> ::netlinker::Decode<'a> for Stat {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("device", "id");
        let mut mode = ::netlinker::Slot::new("device", "mode");
        let mut counter = ::netlinker::Slot::new("device", "counter");
        for attr in ::netlinker::Attrs::new("device", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                4 => mode.put(attr.u8().and_then(::netlinker::convert))?,
                7 => counter.put(attr.u64())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "device",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            mode: mode.required()?,
            counter: counter.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct PeerDo<'a> {
    pub peer: &'a str,
    pub speed: u32,
}
impl<'a> ::netlinker::Decode<'a> for PeerDo<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut peer = ::netlinker::Slot::new("link", "peer");
        let mut speed = ::netlinker::Slot::new("link", "speed");
        for attr in ::netlinker::Attrs::new("link", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => peer.put(attr.str())?,
                2 => speed.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "link",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            peer: peer.required()?,
            speed: speed.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct PeerDump<'a> {
    pub peer: &'a str,
}
impl<'a> ::netlinker::Decode<'a> for PeerDump<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut peer = ::netlinker::Slot::new("link", "peer");
        for attr in ::netlinker::Attrs::new("link", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => peer.put(attr.str())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "link",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { peer: peer.required()? })
    }
}
