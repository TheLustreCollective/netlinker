pub enum Stock {}
impl ::netlinker::Family for Stock {
    const NAME: &'static str = "stock";
    const VERSION: u8 = 1;
    const EVENTS: &'static [u8] = &[12, 13];
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "widths",
            command: 1,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "varied",
            command: 2,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "states",
            command: 3,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "flags",
            command: 4,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "texts",
            command: 5,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "orders",
            command: 6,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "owners",
            command: 7,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "optionals",
            command: 8,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "routes",
            command: 9,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "lists",
            command: 10,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "get",
            command: 11,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "get",
            command: 11,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "begin",
            command: 12,
            kind: ::netlinker::OperationKind::Event,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "notice",
            command: 13,
            kind: ::netlinker::OperationKind::Event,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "counters",
            command: 14,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Idle,
    Busy,
    Gone,
}
impl State {
    /// The name of the entry as the spec writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Busy => "busy",
            Self::Gone => "gone",
        }
    }
}
impl ::core::convert::TryFrom<u8> for State {
    type Error = u8;
    fn try_from(x: u8) -> ::core::result::Result<Self, u8> {
        match x {
            0 => ::core::result::Result::Ok(Self::Idle),
            1 => ::core::result::Result::Ok(Self::Busy),
            2 => ::core::result::Result::Ok(Self::Gone),
            x => ::core::result::Result::Err(x),
        }
    }
}
impl ::core::convert::From<State> for u8 {
    fn from(x: State) -> Self {
        match x {
            State::Idle => 0,
            State::Busy => 1,
            State::Gone => 2,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Widths {
    pub small: u8,
    pub half: u16,
    pub id: u32,
    pub size: u64,
    pub delta: i8,
    pub shift: i16,
    pub offset: i32,
    pub balance: i64,
}
impl<'a> ::netlinker::Decode<'a> for Widths {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut small = ::netlinker::Slot::new("item", "small");
        let mut half = ::netlinker::Slot::new("item", "half");
        let mut id = ::netlinker::Slot::new("item", "id");
        let mut size = ::netlinker::Slot::new("item", "size");
        let mut delta = ::netlinker::Slot::new("item", "delta");
        let mut shift = ::netlinker::Slot::new("item", "shift");
        let mut offset = ::netlinker::Slot::new("item", "offset");
        let mut balance = ::netlinker::Slot::new("item", "balance");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => small.put(attr.u8())?,
                3 => half.put(attr.u16())?,
                4 => id.put(attr.u32())?,
                5 => size.put(attr.u64())?,
                6 => delta.put(attr.i8())?,
                7 => shift.put(attr.i16())?,
                8 => offset.put(attr.i32())?,
                9 => balance.put(attr.i64())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            small: small.required()?,
            half: half.required()?,
            id: id.required()?,
            size: size.required()?,
            delta: delta.required()?,
            shift: shift.required()?,
            offset: offset.required()?,
            balance: balance.required()?,
        })
    }
}
impl ::netlinker::Encode for Widths {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.small.to_ne_bytes())
            .map_err(|e| e.at("item", "small"))?;
        ::netlinker::put(buf, 3, &self.half.to_ne_bytes())
            .map_err(|e| e.at("item", "half"))?;
        ::netlinker::put(buf, 4, &self.id.to_ne_bytes())
            .map_err(|e| e.at("item", "id"))?;
        ::netlinker::put(buf, 5, &self.size.to_ne_bytes())
            .map_err(|e| e.at("item", "size"))?;
        ::netlinker::put(buf, 6, &self.delta.to_ne_bytes())
            .map_err(|e| e.at("item", "delta"))?;
        ::netlinker::put(buf, 7, &self.shift.to_ne_bytes())
            .map_err(|e| e.at("item", "shift"))?;
        ::netlinker::put(buf, 8, &self.offset.to_ne_bytes())
            .map_err(|e| e.at("item", "offset"))?;
        ::netlinker::put(buf, 9, &self.balance.to_ne_bytes())
            .map_err(|e| e.at("item", "balance"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Varied {
    pub count: u64,
    pub change: i64,
}
impl<'a> ::netlinker::Decode<'a> for Varied {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut count = ::netlinker::Slot::new("item", "count");
        let mut change = ::netlinker::Slot::new("item", "change");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                10 => count.put(attr.uint())?,
                11 => change.put(attr.sint())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            count: count.required()?,
            change: change.required()?,
        })
    }
}
impl ::netlinker::Encode for Varied {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put_uint(buf, 10, self.count).map_err(|e| e.at("item", "count"))?;
        ::netlinker::put_sint(buf, 11, self.change).map_err(|e| e.at("item", "change"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct States {
    pub state: State,
}
impl<'a> ::netlinker::Decode<'a> for States {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut state = ::netlinker::Slot::new("item", "state");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                12 => state.put(attr.u8().and_then(::netlinker::convert))?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { state: state.required()? })
    }
}
impl ::netlinker::Encode for States {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 12, &u8::from(self.state).to_ne_bytes())
            .map_err(|e| e.at("item", "state"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Flags {
    pub id: u32,
    pub live: bool,
}
impl<'a> ::netlinker::Decode<'a> for Flags {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("item", "id");
        let mut live = ::netlinker::Slot::new("item", "live");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                4 => id.put(attr.u32())?,
                13 => live.put(attr.flag())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            live: live.present(),
        })
    }
}
impl ::netlinker::Encode for Flags {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 4, &self.id.to_ne_bytes())
            .map_err(|e| e.at("item", "id"))?;
        if self.live {
            ::netlinker::put(buf, 13, &[]).map_err(|e| e.at("item", "live"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Texts<'a> {
    pub name: &'a str,
    pub blob: &'a [u8],
}
impl<'a> ::netlinker::Decode<'a> for Texts<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut name = ::netlinker::Slot::new("item", "name");
        let mut blob = ::netlinker::Slot::new("item", "blob");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                14 => name.put(attr.str())?,
                15 => blob.set(attr.bytes())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            name: name.required()?,
            blob: blob.required()?,
        })
    }
}
impl ::netlinker::Encode for Texts<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put_str(buf, 14, self.name).map_err(|e| e.at("item", "name"))?;
        ::netlinker::put(buf, 15, self.blob).map_err(|e| e.at("item", "blob"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Orders {
    pub port: u16,
    pub addr: u32,
}
impl<'a> ::netlinker::Decode<'a> for Orders {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut port = ::netlinker::Slot::new("item", "port");
        let mut addr = ::netlinker::Slot::new("item", "addr");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                16 => port.put(attr.u16_be())?,
                17 => addr.put(attr.u32_be())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            port: port.required()?,
            addr: addr.required()?,
        })
    }
}
impl ::netlinker::Encode for Orders {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 16, &self.port.to_be_bytes())
            .map_err(|e| e.at("item", "port"))?;
        ::netlinker::put(buf, 17, &self.addr.to_be_bytes())
            .map_err(|e| e.at("item", "addr"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Owner<'a> {
    pub uid: u32,
    pub alias: ::core::option::Option<&'a str>,
}
impl<'a> ::netlinker::Decode<'a> for Owner<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut uid = ::netlinker::Slot::new("owner", "uid");
        let mut alias = ::netlinker::Slot::new("owner", "alias");
        for attr in ::netlinker::Attrs::new("owner", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => uid.put(attr.u32())?,
                2 => alias.put(attr.str())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "owner",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            uid: uid.required()?,
            alias: alias.optional(),
        })
    }
}
impl ::netlinker::Encode for Owner<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.uid.to_ne_bytes())
            .map_err(|e| e.at("owner", "uid"))?;
        if let ::core::option::Option::Some(x) = self.alias {
            ::netlinker::put_str(buf, 2, x).map_err(|e| e.at("owner", "alias"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Owners<'a> {
    pub id: u32,
    pub owner: Owner<'a>,
}
impl<'a> ::netlinker::Decode<'a> for Owners<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("item", "id");
        let mut owner = ::netlinker::Slot::new("item", "owner");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                4 => id.put(attr.u32())?,
                18 => owner.set(<Owner as ::netlinker::Decode>::decode(attr.bytes())?)?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            owner: owner.required()?,
        })
    }
}
impl ::netlinker::Encode for Owners<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 4, &self.id.to_ne_bytes())
            .map_err(|e| e.at("item", "id"))?;
        let nest = ::netlinker::Nest::begin(buf, 18);
        ::netlinker::Encode::encode(&self.owner, buf)?;
        nest.end(buf).map_err(|e| e.at("item", "owner"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Optionals<'a> {
    pub weight: ::core::option::Option<u32>,
    pub note: ::core::option::Option<&'a str>,
    pub extra: ::core::option::Option<&'a [u8]>,
    pub parent: ::core::option::Option<Owner<'a>>,
}
impl<'a> ::netlinker::Decode<'a> for Optionals<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut weight = ::netlinker::Slot::new("item", "weight");
        let mut note = ::netlinker::Slot::new("item", "note");
        let mut extra = ::netlinker::Slot::new("item", "extra");
        let mut parent = ::netlinker::Slot::new("item", "parent");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                20 => weight.put(attr.u32())?,
                19 => note.put(attr.str())?,
                21 => extra.set(attr.bytes())?,
                22 => parent.set(<Owner as ::netlinker::Decode>::decode(attr.bytes())?)?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            weight: weight.optional(),
            note: note.optional(),
            extra: extra.optional(),
            parent: parent.optional(),
        })
    }
}
impl ::netlinker::Encode for Optionals<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.weight {
            ::netlinker::put(buf, 20, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "weight"))?;
        }
        if let ::core::option::Option::Some(x) = self.note {
            ::netlinker::put_str(buf, 19, x).map_err(|e| e.at("item", "note"))?;
        }
        if let ::core::option::Option::Some(x) = self.extra {
            ::netlinker::put(buf, 21, x).map_err(|e| e.at("item", "extra"))?;
        }
        if let ::core::option::Option::Some(x) = &self.parent {
            let nest = ::netlinker::Nest::begin(buf, 22);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("item", "parent"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub port: u16,
}
impl<'a> ::netlinker::Decode<'a> for Wire {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut port = ::netlinker::Slot::new("wire", "port");
        for attr in ::netlinker::Attrs::new("wire", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => port.put(attr.u16())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "wire",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { port: port.required()? })
    }
}
impl ::netlinker::Encode for Wire {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.port.to_ne_bytes())
            .map_err(|e| e.at("wire", "port"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub wire: ::core::option::Option<Wire>,
    pub hops: ::core::option::Option<u8>,
}
impl<'a> ::netlinker::Decode<'a> for Route {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut wire = ::netlinker::Slot::new("route", "wire");
        let mut hops = ::netlinker::Slot::new("route", "hops");
        for attr in ::netlinker::Attrs::new("route", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => wire.set(<Wire as ::netlinker::Decode>::decode(attr.bytes())?)?,
                2 => hops.put(attr.u8())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "route",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            wire: wire.optional(),
            hops: hops.optional(),
        })
    }
}
impl ::netlinker::Encode for Route {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = &self.wire {
            let nest = ::netlinker::Nest::begin(buf, 1);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("route", "wire"))?;
        }
        if let ::core::option::Option::Some(x) = self.hops {
            ::netlinker::put(buf, 2, &x.to_ne_bytes())
                .map_err(|e| e.at("route", "hops"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum RouteOneOf {
    Wire(Wire),
    Hops(u8),
}
impl ::core::convert::TryFrom<Route> for RouteOneOf {
    type Error = ::netlinker::Error;
    fn try_from(record: Route) -> ::core::result::Result<Self, ::netlinker::Error> {
        let present: [::core::option::Option<Self>; 2] = [
            record.wire.map(Self::Wire),
            record.hops.map(Self::Hops),
        ];
        let mut present = ::core::iter::IntoIterator::into_iter(present).flatten();
        match (present.next(), present.count()) {
            (::core::option::Option::Some(x), 0) => ::core::result::Result::Ok(x),
            (first, rest) => {
                ::core::result::Result::Err(::netlinker::Error::OneOf {
                    set: "route",
                    present: usize::from(first.is_some()) + rest,
                })
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Routes {
    pub route: Route,
}
impl<'a> ::netlinker::Decode<'a> for Routes {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut route = ::netlinker::Slot::new("item", "route");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                23 => route.set(<Route as ::netlinker::Decode>::decode(attr.bytes())?)?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { route: route.required()? })
    }
}
impl ::netlinker::Encode for Routes {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        let nest = ::netlinker::Nest::begin(buf, 23);
        ::netlinker::Encode::encode(&self.route, buf)?;
        nest.end(buf).map_err(|e| e.at("item", "route"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bin {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Bin {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("bin", "id");
        for attr in ::netlinker::Attrs::new("bin", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => id.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "bin",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { id: id.required()? })
    }
}
impl ::netlinker::Encode for Bin {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.id.to_ne_bytes()).map_err(|e| e.at("bin", "id"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub row: u16,
    pub slot: ::std::vec::Vec<u32>,
    pub bin: ::std::vec::Vec<Bin>,
}
impl<'a> ::netlinker::Decode<'a> for Shelf {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut row = ::netlinker::Slot::new("shelf", "row");
        let mut slot = ::netlinker::List::new("shelf", "slot");
        let mut bin = ::netlinker::List::new("shelf", "bin");
        for attr in ::netlinker::Attrs::new("shelf", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => row.put(attr.u16())?,
                2 => slot.put(attr.u32())?,
                3 => bin.set(<Bin as ::netlinker::Decode>::decode(attr.bytes())?),
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "shelf",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            row: row.required()?,
            slot: slot.into_vec(),
            bin: bin.into_vec(),
        })
    }
}
impl ::netlinker::Encode for Shelf {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.row.to_ne_bytes())
            .map_err(|e| e.at("shelf", "row"))?;
        for x in self.slot.iter().copied() {
            ::netlinker::put(buf, 2, &x.to_ne_bytes())
                .map_err(|e| e.at("shelf", "slot"))?;
        }
        for x in &self.bin {
            let nest = ::netlinker::Nest::begin(buf, 3);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("shelf", "bin"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Lists<'a> {
    pub tag: ::std::vec::Vec<u32>,
    pub label: ::std::vec::Vec<&'a str>,
    pub shelf: ::std::vec::Vec<Shelf>,
}
impl<'a> ::netlinker::Decode<'a> for Lists<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut tag = ::netlinker::List::new("item", "tag");
        let mut label = ::netlinker::List::new("item", "label");
        let mut shelf = ::netlinker::List::new("item", "shelf");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                24 => tag.put(attr.u32())?,
                25 => label.put(attr.str())?,
                26 => shelf.set(<Shelf as ::netlinker::Decode>::decode(attr.bytes())?),
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            tag: tag.into_vec(),
            label: label.into_vec(),
            shelf: shelf.into_vec(),
        })
    }
}
impl ::netlinker::Encode for Lists<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        for x in self.tag.iter().copied() {
            ::netlinker::put(buf, 24, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "tag"))?;
        }
        for x in self.label.iter().copied() {
            ::netlinker::put_str(buf, 25, x).map_err(|e| e.at("item", "label"))?;
        }
        for x in &self.shelf {
            let nest = ::netlinker::Nest::begin(buf, 26);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("item", "shelf"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Get<'a> {
    pub id: u32,
    pub name: &'a str,
    pub tag: ::std::vec::Vec<u32>,
}
impl<'a> ::netlinker::Decode<'a> for Get<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("item", "id");
        let mut name = ::netlinker::Slot::new("item", "name");
        let mut tag = ::netlinker::List::new("item", "tag");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                4 => id.put(attr.u32())?,
                14 => name.put(attr.str())?,
                24 => tag.put(attr.u32())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            name: name.required()?,
            tag: tag.into_vec(),
        })
    }
}
impl ::netlinker::Encode for Get<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 4, &self.id.to_ne_bytes())
            .map_err(|e| e.at("item", "id"))?;
        ::netlinker::put_str(buf, 14, self.name).map_err(|e| e.at("item", "name"))?;
        for x in self.tag.iter().copied() {
            ::netlinker::put(buf, 24, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "tag"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Counter<'a> {
    pub name: &'a str,
    pub unit: u8,
    pub count: u64,
    pub limit: ::core::option::Option<u32>,
    pub mark: &'a [u8],
}
impl<'a> ::netlinker::Decode<'a> for Counter<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut name = ::netlinker::Slot::new("counter", "name");
        let mut unit = ::netlinker::Slot::new("counter", "unit");
        let mut count = ::netlinker::Slot::new("counter", "count");
        let mut limit = ::netlinker::Slot::new("counter", "limit");
        let mut mark = ::netlinker::Slot::new("counter", "mark");
        for attr in ::netlinker::Attrs::new("counter", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => name.put(attr.str())?,
                3 => unit.put(attr.u8())?,
                4 => count.put(attr.u64())?,
                5 => limit.put(attr.u32())?,
                6 => mark.set(attr.bytes())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "counter",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            name: name.required()?,
            unit: unit.required()?,
            count: count.required()?,
            limit: limit.optional(),
            mark: mark.required()?,
        })
    }
}
impl ::netlinker::Encode for Counter<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put_str(buf, 2, self.name).map_err(|e| e.at("counter", "name"))?;
        ::netlinker::put(buf, 3, &self.unit.to_ne_bytes())
            .map_err(|e| e.at("counter", "unit"))?;
        ::netlinker::put(buf, 4, &self.count.to_ne_bytes())
            .map_err(|e| e.at("counter", "count"))?;
        if let ::core::option::Option::Some(x) = self.limit {
            ::netlinker::put(buf, 5, &x.to_ne_bytes())
                .map_err(|e| e.at("counter", "limit"))?;
        }
        ::netlinker::put(buf, 6, self.mark).map_err(|e| e.at("counter", "mark"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Counters<'a> {
    pub counter: ::std::vec::Vec<Counter<'a>>,
}
impl<'a> ::netlinker::Decode<'a> for Counters<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut counter = ::netlinker::List::new("item", "counter");
        for attr in ::netlinker::Attrs::new("item", payload) {
            let attr = attr?;
            match attr.kind() {
                27 => {
                    counter.set(<Counter as ::netlinker::Decode>::decode(attr.bytes())?)
                }
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "item",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            counter: counter.into_vec(),
        })
    }
}
impl ::netlinker::Encode for Counters<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        for x in &self.counter {
            let nest = ::netlinker::Nest::begin(buf, 27);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("item", "counter"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct WidthsRequest;
impl ::netlinker::Encode for WidthsRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for WidthsRequest {
    type Family = Stock;
    type Reply<'r> = Widths;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Dump for WidthsRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct VariedRequest;
impl ::netlinker::Encode for VariedRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for VariedRequest {
    type Family = Stock;
    type Reply<'r> = Varied;
    const COMMAND: u8 = 2;
}
impl ::netlinker::Dump for VariedRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct StatesRequest;
impl ::netlinker::Encode for StatesRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for StatesRequest {
    type Family = Stock;
    type Reply<'r> = States;
    const COMMAND: u8 = 3;
}
impl ::netlinker::Dump for StatesRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct FlagsRequest;
impl ::netlinker::Encode for FlagsRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for FlagsRequest {
    type Family = Stock;
    type Reply<'r> = Flags;
    const COMMAND: u8 = 4;
}
impl ::netlinker::Dump for FlagsRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct TextsRequest;
impl ::netlinker::Encode for TextsRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for TextsRequest {
    type Family = Stock;
    type Reply<'r> = Texts<'r>;
    const COMMAND: u8 = 5;
}
impl ::netlinker::Dump for TextsRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct OrdersRequest;
impl ::netlinker::Encode for OrdersRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for OrdersRequest {
    type Family = Stock;
    type Reply<'r> = Orders;
    const COMMAND: u8 = 6;
}
impl ::netlinker::Dump for OrdersRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct OwnersRequest;
impl ::netlinker::Encode for OwnersRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for OwnersRequest {
    type Family = Stock;
    type Reply<'r> = Owners<'r>;
    const COMMAND: u8 = 7;
}
impl ::netlinker::Dump for OwnersRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct OptionalsRequest;
impl ::netlinker::Encode for OptionalsRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for OptionalsRequest {
    type Family = Stock;
    type Reply<'r> = Optionals<'r>;
    const COMMAND: u8 = 8;
}
impl ::netlinker::Dump for OptionalsRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct RoutesRequest;
impl ::netlinker::Encode for RoutesRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for RoutesRequest {
    type Family = Stock;
    type Reply<'r> = Routes;
    const COMMAND: u8 = 9;
}
impl ::netlinker::Dump for RoutesRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct ListsRequest;
impl ::netlinker::Encode for ListsRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for ListsRequest {
    type Family = Stock;
    type Reply<'r> = Lists<'r>;
    const COMMAND: u8 = 10;
}
impl ::netlinker::Dump for ListsRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDoRequest {
    pub id: u32,
}
impl ::netlinker::Encode for GetDoRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 4, &self.id.to_ne_bytes())
            .map_err(|e| e.at("item", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDoRequest {
    type Family = Stock;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 11;
}
impl ::netlinker::Do for GetDoRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDumpRequest;
impl ::netlinker::Encode for GetDumpRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDumpRequest {
    type Family = Stock;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 11;
}
impl ::netlinker::Dump for GetDumpRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct CountersRequest;
impl ::netlinker::Encode for CountersRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for CountersRequest {
    type Family = Stock;
    type Reply<'r> = Counters<'r>;
    const COMMAND: u8 = 14;
}
impl ::netlinker::Dump for CountersRequest {}
pub struct StockClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> StockClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn widths_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, WidthsRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&WidthsRequest).await
    }
    pub async fn varied_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, VariedRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&VariedRequest).await
    }
    pub async fn states_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, StatesRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&StatesRequest).await
    }
    pub async fn flags_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, FlagsRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&FlagsRequest).await
    }
    pub async fn texts_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, TextsRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&TextsRequest).await
    }
    pub async fn orders_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, OrdersRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&OrdersRequest).await
    }
    pub async fn owners_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, OwnersRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&OwnersRequest).await
    }
    pub async fn optionals_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, OptionalsRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&OptionalsRequest).await
    }
    pub async fn routes_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, RoutesRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&RoutesRequest).await
    }
    pub async fn lists_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, ListsRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&ListsRequest).await
    }
    pub async fn get(
        &mut self,
        request: &GetDoRequest,
    ) -> ::core::result::Result<Get<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn get_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, GetDumpRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&GetDumpRequest).await
    }
    pub async fn counters_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, CountersRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&CountersRequest).await
    }
}
