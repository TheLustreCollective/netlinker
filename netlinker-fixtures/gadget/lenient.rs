pub enum Gadget {}
impl ::netlinker::Family for Gadget {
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Idle,
    Busy,
    Gone,
    OutOfService,
}
impl Mode {
    /// The name of the entry as the spec writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Busy => "busy",
            Self::Gone => "gone",
            Self::OutOfService => "out-of-service",
        }
    }
}
impl ::core::convert::TryFrom<u8> for Mode {
    type Error = u8;
    fn try_from(x: u8) -> ::core::result::Result<Self, u8> {
        match x {
            1 => ::core::result::Result::Ok(Self::Idle),
            2 => ::core::result::Result::Ok(Self::Busy),
            3 => ::core::result::Result::Ok(Self::Gone),
            20 => ::core::result::Result::Ok(Self::OutOfService),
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
            Mode::OutOfService => 20,
        }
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
                _ => {}
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            mode: mode.required()?,
            counter: counter.required()?,
        })
    }
}
impl ::netlinker::Encode for Stat {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("device", "id"))?;
        ::netlinker::put(buf, 4, &u8::from(self.mode).to_ne_bytes())
            .map_err(|e| e.at("device", "mode"))?;
        ::netlinker::put(buf, 7, &self.counter.to_ne_bytes())
            .map_err(|e| e.at("device", "counter"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct StatRequest {
    pub id: u32,
}
impl ::netlinker::Encode for StatRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("device", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for StatRequest {
    type Family = Gadget;
    type Reply<'r> = Stat;
    const COMMAND: u8 = 2;
}
impl ::netlinker::Do for StatRequest {}
pub struct GadgetClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> GadgetClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn stat(
        &mut self,
        request: &StatRequest,
    ) -> ::core::result::Result<Stat, ::netlinker::Error> {
        self.inner.call(request).await
    }
}
