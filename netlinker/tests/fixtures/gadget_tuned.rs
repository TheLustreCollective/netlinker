pub enum Widget {}
impl ::netlinker::Family for Widget {
    const NAME: &'static str = "gadget";
    const VERSION: u8 = 2;
}
#[derive(Clone, Debug, PartialEq)]
#[derive(Eq)]
pub struct Status {
    #[doc(alias = "ident")]
    pub id: u32,
    pub mode: super::strict::Mode,
    pub count: u64,
}
impl<'a> ::netlinker::Decode<'a> for Status {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("device", "id");
        let mut mode = ::netlinker::Slot::new("device", "mode");
        let mut count = ::netlinker::Slot::new("device", "counter");
        for attr in ::netlinker::Attrs::new("device", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                4 => mode.put(attr.u8().and_then(::netlinker::convert))?,
                7 => count.put(attr.u64())?,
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
            count: count.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Peer<'a> {
    pub peer: &'a str,
    pub speed: u32,
}
impl<'a> ::netlinker::Decode<'a> for Peer<'a> {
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
pub struct Get<'a> {
    #[doc(alias = "ident")]
    pub id: u32,
    pub name: ::core::option::Option<&'a str>,
    pub mode: super::strict::Mode,
    pub online: bool,
    pub port: super::Port,
    pub count: u64,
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
    pub link: Peer<'a>,
    pub history: ::std::vec::Vec<Peer<'a>>,
}
impl<'a> ::netlinker::Decode<'a> for Get<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("device", "id");
        let mut name = ::netlinker::Slot::new("device", "name");
        let mut mode = ::netlinker::Slot::new("device", "mode");
        let mut online = ::netlinker::Slot::new("device", "online");
        let mut port = ::netlinker::Slot::new("device", "port");
        let mut count = ::netlinker::Slot::new("device", "counter");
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
                6 => port.put(attr.u16_be().and_then(::netlinker::convert))?,
                7 => count.put(attr.u64())?,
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
                19 => link.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?)?,
                20 => history.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?),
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
            name: name.optional(),
            mode: mode.required()?,
            online: online.present(),
            port: port.required()?,
            count: count.required()?,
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
#[derive(Eq)]
pub struct StatusRequest {
    #[doc(alias = "ident")]
    pub id: u32,
}
impl ::netlinker::Encode for StatusRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("device", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for StatusRequest {
    type Family = Widget;
    type Reply<'r> = Status;
    const COMMAND: u8 = 2;
}
impl ::netlinker::Do for StatusRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDoRequest {
    #[doc(alias = "ident")]
    pub id: u32,
}
impl ::netlinker::Encode for GetDoRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("device", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDoRequest {
    type Family = Widget;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for GetDoRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDumpRequest<'a> {
    pub name: ::core::option::Option<&'a str>,
}
impl ::netlinker::Encode for GetDumpRequest<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.name {
            ::netlinker::put_str(buf, 3, x).map_err(|e| e.at("device", "name"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDumpRequest<'_> {
    type Family = Widget;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Dump for GetDumpRequest<'_> {}
