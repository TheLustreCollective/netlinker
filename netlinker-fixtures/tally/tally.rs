pub enum Tally {}
impl ::netlinker::Family for Tally {
    const NAME: &'static str = "tally";
    const VERSION: u8 = 1;
    const EVENTS: &'static [u8] = &[6];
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
            name: "reset",
            command: 2,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::Admin,
        },
        ::netlinker::Operation {
            name: "walk",
            command: 3,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "sample",
            command: 4,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "count",
            command: 5,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "changed",
            command: 6,
            kind: ::netlinker::OperationKind::Event,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Idle,
    Busy,
}
impl Mode {
    /// The name of the entry as the spec writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Busy => "busy",
        }
    }
}
impl ::core::convert::TryFrom<u8> for Mode {
    type Error = u8;
    fn try_from(x: u8) -> ::core::result::Result<Self, u8> {
        match x {
            1 => ::core::result::Result::Ok(Self::Idle),
            2 => ::core::result::Result::Ok(Self::Busy),
            x => ::core::result::Result::Err(x),
        }
    }
}
impl ::core::convert::From<Mode> for u8 {
    fn from(x: Mode) -> Self {
        match x {
            Mode::Idle => 1,
            Mode::Busy => 2,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub addr: u32,
}
impl<'a> ::netlinker::Decode<'a> for Peer {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut addr = ::netlinker::Slot::new("peer", "addr");
        for attr in ::netlinker::Attrs::new("peer", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => addr.put(attr.u32_be())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "peer",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { addr: addr.required()? })
    }
}
impl ::netlinker::Encode for Peer {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.addr.to_be_bytes())
            .map_err(|e| e.at("peer", "addr"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Via {
    pub peer: ::core::option::Option<Peer>,
    pub port: ::core::option::Option<u16>,
}
impl<'a> ::netlinker::Decode<'a> for Via {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut peer = ::netlinker::Slot::new("via", "peer");
        let mut port = ::netlinker::Slot::new("via", "port");
        for attr in ::netlinker::Attrs::new("via", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => peer.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?)?,
                2 => port.put(attr.u16())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "via",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            peer: peer.optional(),
            port: port.optional(),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum ViaOneOf {
    Peer(Peer),
    Port(u16),
}
impl ::core::convert::TryFrom<Via> for ViaOneOf {
    type Error = ::netlinker::Error;
    fn try_from(record: Via) -> ::core::result::Result<Self, ::netlinker::Error> {
        let present: [::core::option::Option<Self>; 2] = [
            record.peer.map(Self::Peer),
            record.port.map(Self::Port),
        ];
        let mut present = ::core::iter::IntoIterator::into_iter(present).flatten();
        match (present.next(), present.count()) {
            (::core::option::Option::Some(x), 0) => ::core::result::Result::Ok(x),
            (first, rest) => {
                ::core::result::Result::Err(::netlinker::Error::OneOf {
                    set: "via",
                    present: usize::from(first.is_some()) + rest,
                })
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Get<'a> {
    pub id: u32,
    pub name: &'a str,
    pub mode: Mode,
    pub limit: ::core::option::Option<u64>,
    pub note: ::core::option::Option<&'a str>,
    pub peer: Peer,
    pub via: Via,
    pub tag: ::std::vec::Vec<u32>,
}
impl<'a> ::netlinker::Decode<'a> for Get<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("tally", "id");
        let mut name = ::netlinker::Slot::new("tally", "name");
        let mut mode = ::netlinker::Slot::new("tally", "mode");
        let mut limit = ::netlinker::Slot::new("tally", "limit");
        let mut note = ::netlinker::Slot::new("tally", "note");
        let mut peer = ::netlinker::Slot::new("tally", "peer");
        let mut via = ::netlinker::Slot::new("tally", "via");
        let mut tag = ::netlinker::List::new("tally", "tag");
        for attr in ::netlinker::Attrs::new("tally", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                3 => name.put(attr.str())?,
                7 => mode.put(attr.u8().and_then(::netlinker::convert))?,
                5 => limit.put(attr.u64())?,
                10 => note.put(attr.str())?,
                4 => peer.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?)?,
                11 => via.set(<Via as ::netlinker::Decode>::decode(attr.bytes())?)?,
                8 => tag.put(attr.u32())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "tally",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            name: name.required()?,
            mode: mode.required()?,
            limit: limit.optional(),
            note: note.optional(),
            peer: peer.required()?,
            via: via.required()?,
            tag: tag.into_vec(),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Walk {
    pub tag: ::std::vec::Vec<u32>,
    pub peers: ::std::vec::Vec<Peer>,
    pub hosts: ::std::vec::Vec<Peer>,
}
impl<'a> ::netlinker::Decode<'a> for Walk {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut tag = ::netlinker::List::new("tally", "tag");
        let mut peers = ::netlinker::List::new("tally", "peers");
        let mut hosts = ::netlinker::List::new("tally", "hosts");
        for attr in ::netlinker::Attrs::new("tally", payload) {
            let attr = attr?;
            match attr.kind() {
                8 => tag.put(attr.u32())?,
                9 => peers.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?),
                12 => hosts.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?),
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "tally",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            tag: tag.into_vec(),
            peers: peers.into_vec(),
            hosts: hosts.into_vec(),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sample<'a> {
    pub small: u8,
    pub half: u16,
    pub word: u32,
    pub size: u64,
    pub delta: i8,
    pub shift: i16,
    pub offset: i32,
    pub balance: i64,
    pub count: u64,
    pub change: i64,
    pub live: bool,
    pub port: u16,
    pub addr: u32,
    pub label: &'a str,
    pub blob: &'a [u8],
}
impl<'a> ::netlinker::Decode<'a> for Sample<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut small = ::netlinker::Slot::new("sample", "small");
        let mut half = ::netlinker::Slot::new("sample", "half");
        let mut word = ::netlinker::Slot::new("sample", "word");
        let mut size = ::netlinker::Slot::new("sample", "size");
        let mut delta = ::netlinker::Slot::new("sample", "delta");
        let mut shift = ::netlinker::Slot::new("sample", "shift");
        let mut offset = ::netlinker::Slot::new("sample", "offset");
        let mut balance = ::netlinker::Slot::new("sample", "balance");
        let mut count = ::netlinker::Slot::new("sample", "count");
        let mut change = ::netlinker::Slot::new("sample", "change");
        let mut live = ::netlinker::Slot::new("sample", "live");
        let mut port = ::netlinker::Slot::new("sample", "port");
        let mut addr = ::netlinker::Slot::new("sample", "addr");
        let mut label = ::netlinker::Slot::new("sample", "label");
        let mut blob = ::netlinker::Slot::new("sample", "blob");
        for attr in ::netlinker::Attrs::new("sample", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => small.put(attr.u8())?,
                3 => half.put(attr.u16())?,
                4 => word.put(attr.u32())?,
                5 => size.put(attr.u64())?,
                6 => delta.put(attr.i8())?,
                7 => shift.put(attr.i16())?,
                8 => offset.put(attr.i32())?,
                9 => balance.put(attr.i64())?,
                10 => count.put(attr.uint())?,
                11 => change.put(attr.sint())?,
                12 => live.put(attr.flag())?,
                13 => port.put(attr.u16_be())?,
                14 => addr.put(attr.u32_be())?,
                15 => label.put(attr.str())?,
                16 => blob.set(attr.bytes())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "sample",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            small: small.required()?,
            half: half.required()?,
            word: word.required()?,
            size: size.required()?,
            delta: delta.required()?,
            shift: shift.required()?,
            offset: offset.required()?,
            balance: balance.required()?,
            count: count.required()?,
            change: change.required()?,
            live: live.present(),
            port: port.required()?,
            addr: addr.required()?,
            label: label.required()?,
            blob: blob.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Count {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Count {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("tally", "id");
        for attr in ::netlinker::Attrs::new("tally", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "tally",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { id: id.required()? })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDoRequest {
    pub id: u32,
    pub peer: ::core::option::Option<Peer>,
    pub limit: ::core::option::Option<u64>,
    pub offset: ::core::option::Option<i32>,
    pub mode: ::core::option::Option<Mode>,
}
impl ::netlinker::Encode for GetDoRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("tally", "id"))?;
        if let ::core::option::Option::Some(x) = &self.peer {
            let nest = ::netlinker::Nest::begin(buf, 4);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("tally", "peer"))?;
        }
        if let ::core::option::Option::Some(x) = self.limit {
            ::netlinker::put(buf, 5, &x.to_ne_bytes())
                .map_err(|e| e.at("tally", "limit"))?;
        }
        if let ::core::option::Option::Some(x) = self.offset {
            ::netlinker::put(buf, 6, &x.to_ne_bytes())
                .map_err(|e| e.at("tally", "offset"))?;
        }
        if let ::core::option::Option::Some(x) = self.mode {
            ::netlinker::put(buf, 7, &u8::from(x).to_ne_bytes())
                .map_err(|e| e.at("tally", "mode"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDoRequest {
    type Family = Tally;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for GetDoRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDumpRequest {
    pub mode: ::core::option::Option<Mode>,
    pub tag: ::std::vec::Vec<u32>,
}
impl ::netlinker::Encode for GetDumpRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.mode {
            ::netlinker::put(buf, 7, &u8::from(x).to_ne_bytes())
                .map_err(|e| e.at("tally", "mode"))?;
        }
        for x in self.tag.iter().copied() {
            ::netlinker::put(buf, 8, &x.to_ne_bytes())
                .map_err(|e| e.at("tally", "tag"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDumpRequest {
    type Family = Tally;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Dump for GetDumpRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct ResetRequest;
impl ::netlinker::Encode for ResetRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for ResetRequest {
    type Family = Tally;
    type Reply<'r> = ();
    const COMMAND: u8 = 2;
}
impl ::netlinker::Do for ResetRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct WalkRequest;
impl ::netlinker::Encode for WalkRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for WalkRequest {
    type Family = Tally;
    type Reply<'r> = Walk;
    const COMMAND: u8 = 3;
}
impl ::netlinker::Dump for WalkRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct SampleRequest;
impl ::netlinker::Encode for SampleRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for SampleRequest {
    type Family = Tally;
    type Reply<'r> = Sample<'r>;
    const COMMAND: u8 = 4;
}
impl ::netlinker::Do for SampleRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct CountRequest;
impl ::netlinker::Encode for CountRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for CountRequest {
    type Family = Tally;
    type Reply<'r> = Count;
    const COMMAND: u8 = 5;
}
impl ::netlinker::Dump for CountRequest {}
pub struct TallyClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> TallyClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn get(
        &mut self,
        request: &GetDoRequest,
    ) -> ::core::result::Result<Get<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn get_dump(
        &mut self,
        request: &GetDumpRequest,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, GetDumpRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(request).await
    }
    pub async fn reset(&mut self) -> ::core::result::Result<(), ::netlinker::Error> {
        self.inner.call(&ResetRequest).await
    }
    pub async fn walk_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, WalkRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&WalkRequest).await
    }
    pub async fn sample(
        &mut self,
    ) -> ::core::result::Result<Sample<'_>, ::netlinker::Error> {
        self.inner.call(&SampleRequest).await
    }
    pub async fn count_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, CountRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&CountRequest).await
    }
}
