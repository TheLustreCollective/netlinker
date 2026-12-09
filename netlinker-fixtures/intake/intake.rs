pub enum Intake {}
impl ::netlinker::Family for Intake {
    const NAME: &'static str = "intake";
    const VERSION: u8 = 1;
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "put",
            command: 1,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "get",
            command: 2,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "get",
            command: 2,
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
pub struct Home<'a> {
    pub path: ::core::option::Option<&'a str>,
}
impl<'a> ::netlinker::Decode<'a> for Home<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut path = ::netlinker::Slot::new("home", "path");
        for attr in ::netlinker::Attrs::new("home", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => path.put(attr.str())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "home",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { path: path.optional() })
    }
}
impl ::netlinker::Encode for Home<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.path {
            ::netlinker::put_str(buf, 1, x).map_err(|e| e.at("home", "path"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Owner<'a> {
    pub uid: ::core::option::Option<u32>,
    pub home: ::core::option::Option<Home<'a>>,
}
impl<'a> ::netlinker::Decode<'a> for Owner<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut uid = ::netlinker::Slot::new("owner", "uid");
        let mut home = ::netlinker::Slot::new("owner", "home");
        for attr in ::netlinker::Attrs::new("owner", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => uid.put(attr.u32())?,
                2 => home.set(<Home as ::netlinker::Decode>::decode(attr.bytes())?)?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "owner",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            uid: uid.optional(),
            home: home.optional(),
        })
    }
}
impl ::netlinker::Encode for Owner<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.uid {
            ::netlinker::put(buf, 1, &x.to_ne_bytes())
                .map_err(|e| e.at("owner", "uid"))?;
        }
        if let ::core::option::Option::Some(x) = &self.home {
            let nest = ::netlinker::Nest::begin(buf, 2);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("owner", "home"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub row: ::core::option::Option<u16>,
    pub slot: ::std::vec::Vec<u32>,
}
impl<'a> ::netlinker::Decode<'a> for Shelf {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut row = ::netlinker::Slot::new("shelf", "row");
        let mut slot = ::netlinker::List::new("shelf", "slot");
        for attr in ::netlinker::Attrs::new("shelf", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => row.put(attr.u16())?,
                2 => slot.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "shelf",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            row: row.optional(),
            slot: slot.into_vec(),
        })
    }
}
impl ::netlinker::Encode for Shelf {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.row {
            ::netlinker::put(buf, 1, &x.to_ne_bytes())
                .map_err(|e| e.at("shelf", "row"))?;
        }
        for x in self.slot.iter().copied() {
            ::netlinker::put(buf, 2, &x.to_ne_bytes())
                .map_err(|e| e.at("shelf", "slot"))?;
        }
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct PutRequest<'a> {
    pub small: ::core::option::Option<u8>,
    pub half: ::core::option::Option<u16>,
    pub id: ::core::option::Option<u32>,
    pub size: ::core::option::Option<u64>,
    pub delta: ::core::option::Option<i8>,
    pub shift: ::core::option::Option<i16>,
    pub offset: ::core::option::Option<i32>,
    pub balance: ::core::option::Option<i64>,
    pub count: ::core::option::Option<u64>,
    pub change: ::core::option::Option<i64>,
    pub port: ::core::option::Option<u16>,
    pub addr: ::core::option::Option<u32>,
    pub state: ::core::option::Option<State>,
    pub live: bool,
    pub name: ::core::option::Option<&'a str>,
    pub blob: ::core::option::Option<&'a [u8]>,
    pub owner: ::core::option::Option<Owner<'a>>,
    pub tag: ::std::vec::Vec<u32>,
    pub label: ::std::vec::Vec<&'a str>,
    pub shelf: ::std::vec::Vec<Shelf>,
}
impl ::netlinker::Encode for PutRequest<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.small {
            ::netlinker::put(buf, 2, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "small"))?;
        }
        if let ::core::option::Option::Some(x) = self.half {
            ::netlinker::put(buf, 3, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "half"))?;
        }
        if let ::core::option::Option::Some(x) = self.id {
            ::netlinker::put(buf, 4, &x.to_ne_bytes()).map_err(|e| e.at("item", "id"))?;
        }
        if let ::core::option::Option::Some(x) = self.size {
            ::netlinker::put(buf, 5, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "size"))?;
        }
        if let ::core::option::Option::Some(x) = self.delta {
            ::netlinker::put(buf, 6, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "delta"))?;
        }
        if let ::core::option::Option::Some(x) = self.shift {
            ::netlinker::put(buf, 7, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "shift"))?;
        }
        if let ::core::option::Option::Some(x) = self.offset {
            ::netlinker::put(buf, 8, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "offset"))?;
        }
        if let ::core::option::Option::Some(x) = self.balance {
            ::netlinker::put(buf, 9, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "balance"))?;
        }
        if let ::core::option::Option::Some(x) = self.count {
            ::netlinker::put_uint(buf, 10, x).map_err(|e| e.at("item", "count"))?;
        }
        if let ::core::option::Option::Some(x) = self.change {
            ::netlinker::put_sint(buf, 11, x).map_err(|e| e.at("item", "change"))?;
        }
        if let ::core::option::Option::Some(x) = self.port {
            ::netlinker::put(buf, 12, &x.to_be_bytes())
                .map_err(|e| e.at("item", "port"))?;
        }
        if let ::core::option::Option::Some(x) = self.addr {
            ::netlinker::put(buf, 13, &x.to_be_bytes())
                .map_err(|e| e.at("item", "addr"))?;
        }
        if let ::core::option::Option::Some(x) = self.state {
            ::netlinker::put(buf, 14, &u8::from(x).to_ne_bytes())
                .map_err(|e| e.at("item", "state"))?;
        }
        if self.live {
            ::netlinker::put(buf, 15, &[]).map_err(|e| e.at("item", "live"))?;
        }
        if let ::core::option::Option::Some(x) = self.name {
            ::netlinker::put_str(buf, 16, x).map_err(|e| e.at("item", "name"))?;
        }
        if let ::core::option::Option::Some(x) = self.blob {
            ::netlinker::put(buf, 17, x).map_err(|e| e.at("item", "blob"))?;
        }
        if let ::core::option::Option::Some(x) = &self.owner {
            let nest = ::netlinker::Nest::begin(buf, 18);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("item", "owner"))?;
        }
        for x in self.tag.iter().copied() {
            ::netlinker::put(buf, 19, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "tag"))?;
        }
        for x in self.label.iter().copied() {
            ::netlinker::put_str(buf, 20, x).map_err(|e| e.at("item", "label"))?;
        }
        for x in &self.shelf {
            let nest = ::netlinker::Nest::begin(buf, 21);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("item", "shelf"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for PutRequest<'_> {
    type Family = Intake;
    type Reply<'r> = ();
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for PutRequest<'_> {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDoRequest {
    pub id: ::core::option::Option<u32>,
}
impl ::netlinker::Encode for GetDoRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.id {
            ::netlinker::put(buf, 4, &x.to_ne_bytes()).map_err(|e| e.at("item", "id"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDoRequest {
    type Family = Intake;
    type Reply<'r> = ();
    const COMMAND: u8 = 2;
}
impl ::netlinker::Do for GetDoRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct GetDumpRequest {
    pub state: ::core::option::Option<State>,
    pub tag: ::std::vec::Vec<u32>,
}
impl ::netlinker::Encode for GetDumpRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        if let ::core::option::Option::Some(x) = self.state {
            ::netlinker::put(buf, 14, &u8::from(x).to_ne_bytes())
                .map_err(|e| e.at("item", "state"))?;
        }
        for x in self.tag.iter().copied() {
            ::netlinker::put(buf, 19, &x.to_ne_bytes())
                .map_err(|e| e.at("item", "tag"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetDumpRequest {
    type Family = Intake;
    type Reply<'r> = ();
    const COMMAND: u8 = 2;
}
impl ::netlinker::Dump for GetDumpRequest {}
pub struct IntakeClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> IntakeClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn put(
        &mut self,
        request: &PutRequest<'_>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn get(
        &mut self,
        request: &GetDoRequest,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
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
}
