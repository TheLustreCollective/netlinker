pub enum Relay {}
impl ::netlinker::Family for Relay {
    const NAME: &'static str = "relay";
    const VERSION: u8 = 1;
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "get",
            command: 1,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
    ];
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
#[derive(Clone, Debug, PartialEq)]
pub struct Radio<'a> {
    pub band: &'a str,
}
impl<'a> ::netlinker::Decode<'a> for Radio<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut band = ::netlinker::Slot::new("radio", "band");
        for attr in ::netlinker::Attrs::new("radio", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => band.put(attr.str_unterminated_ok())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "radio",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { band: band.required()? })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Via<'a> {
    pub wire: ::core::option::Option<Wire>,
    pub radio: ::core::option::Option<Radio<'a>>,
}
impl<'a> ::netlinker::Decode<'a> for Via<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut wire = ::netlinker::Slot::new("via", "wire");
        let mut radio = ::netlinker::Slot::new("via", "radio");
        for attr in ::netlinker::Attrs::new("via", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => wire.set(<Wire as ::netlinker::Decode>::decode(attr.bytes())?)?,
                2 => radio.set(<Radio as ::netlinker::Decode>::decode(attr.bytes())?)?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "via",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            wire: wire.optional(),
            radio: radio.optional(),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum ViaOneOf<'a> {
    Wire(Wire),
    Radio(Radio<'a>),
}
impl<'a> ::core::convert::TryFrom<Via<'a>> for ViaOneOf<'a> {
    type Error = ::netlinker::Error;
    fn try_from(record: Via<'a>) -> ::core::result::Result<Self, ::netlinker::Error> {
        let present: [::core::option::Option<Self>; 2] = [
            record.wire.map(Self::Wire),
            record.radio.map(Self::Radio),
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
    pub via: Via<'a>,
}
impl<'a> ::netlinker::Decode<'a> for Get<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("route", "id");
        let mut via = ::netlinker::Slot::new("route", "via");
        for attr in ::netlinker::Attrs::new("route", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => id.put(attr.u32())?,
                2 => via.set(<Via as ::netlinker::Decode>::decode(attr.bytes())?)?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "route",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            via: via.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct GetRequest {
    pub id: u32,
}
impl ::netlinker::Encode for GetRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.id.to_ne_bytes())
            .map_err(|e| e.at("route", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetRequest {
    type Family = Relay;
    type Reply<'r> = Get<'r>;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for GetRequest {
    const ACK: bool = false;
}
pub struct RelayClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> RelayClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn get(
        &mut self,
        request: &GetRequest,
    ) -> ::core::result::Result<Get<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
}
