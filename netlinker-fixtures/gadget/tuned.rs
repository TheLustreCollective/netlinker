pub enum Widget {}
impl ::netlinker::Family for Widget {
    const NAME: &'static str = "gadget";
    const VERSION: u8 = 2;
    const EVENTS: &'static [u8] = &[5];
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "get",
            command: 1,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "get",
            command: 1,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "stat",
            command: 2,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "peer",
            command: 3,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "peer",
            command: 3,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "set",
            command: 4,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "begin",
            command: 5,
            kind: ::netlinker::OperationKind::Event,
            permission: ::netlinker::Permission::None,
        },
    ];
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
impl ::netlinker::Encode for Status {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("device", "id"))?;
        ::netlinker::put(buf, 4, &u8::from(self.mode).to_ne_bytes())
            .map_err(|e| e.at("device", "mode"))?;
        ::netlinker::put(buf, 7, &self.count.to_ne_bytes())
            .map_err(|e| e.at("device", "counter"))?;
        ::core::result::Result::Ok(())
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
impl ::netlinker::Encode for Peer<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put_str(buf, 1, self.peer).map_err(|e| e.at("link", "peer"))?;
        ::netlinker::put(buf, 2, &self.speed.to_ne_bytes())
            .map_err(|e| e.at("link", "speed"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Get<'a> {
    #[doc(alias = "ident")]
    pub id: u32,
    pub name: &'a str,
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
            name: name.required()?,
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
impl ::netlinker::Encode for Get<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("device", "id"))?;
        ::netlinker::put_str(buf, 3, self.name).map_err(|e| e.at("device", "name"))?;
        ::netlinker::put(buf, 4, &u8::from(self.mode).to_ne_bytes())
            .map_err(|e| e.at("device", "mode"))?;
        if self.online {
            ::netlinker::put(buf, 5, &[]).map_err(|e| e.at("device", "online"))?;
        }
        ::netlinker::put(buf, 6, &u16::from(self.port).to_be_bytes())
            .map_err(|e| e.at("device", "port"))?;
        ::netlinker::put(buf, 7, &self.count.to_ne_bytes())
            .map_err(|e| e.at("device", "counter"))?;
        ::netlinker::put(buf, 8, &self.offset.to_ne_bytes())
            .map_err(|e| e.at("device", "offset"))?;
        ::netlinker::put_uint(buf, 9, self.size).map_err(|e| e.at("device", "size"))?;
        ::netlinker::put_sint(buf, 10, self.delta).map_err(|e| e.at("device", "delta"))?;
        ::netlinker::put(buf, 11, &self.level.to_ne_bytes())
            .map_err(|e| e.at("device", "level"))?;
        ::netlinker::put(buf, 12, &self.tilt.to_ne_bytes())
            .map_err(|e| e.at("device", "tilt"))?;
        ::netlinker::put(buf, 13, &self.skew.to_ne_bytes())
            .map_err(|e| e.at("device", "skew"))?;
        ::netlinker::put(buf, 14, &self.drift.to_ne_bytes())
            .map_err(|e| e.at("device", "drift"))?;
        ::netlinker::put(buf, 15, &self.caps.to_ne_bytes())
            .map_err(|e| e.at("device", "caps"))?;
        ::netlinker::put(buf, 16, self.hash).map_err(|e| e.at("device", "hash"))?;
        for x in self.addr.iter().copied() {
            ::netlinker::put(buf, 17, &x.to_ne_bytes())
                .map_err(|e| e.at("device", "addr"))?;
        }
        for x in self.alias.iter().copied() {
            ::netlinker::put_str(buf, 18, x).map_err(|e| e.at("device", "alias"))?;
        }
        let nest = ::netlinker::Nest::begin(buf, 19);
        ::netlinker::Encode::encode(&self.link, buf)?;
        nest.end(buf).map_err(|e| e.at("device", "link"))?;
        for x in &self.history {
            let nest = ::netlinker::Nest::begin(buf, 20);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("device", "history"))?;
        }
        ::core::result::Result::Ok(())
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
pub struct WidgetClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> WidgetClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn stat(
        &mut self,
        request: &StatusRequest,
    ) -> ::core::result::Result<Status, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn get(
        &mut self,
        request: &GetDoRequest,
    ) -> ::core::result::Result<Get<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn get_dump<'r>(
        &mut self,
        request: &GetDumpRequest<'r>,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, GetDumpRequest<'r>>,
        ::netlinker::Error,
    > {
        self.inner.dump(request).await
    }
}
