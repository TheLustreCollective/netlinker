pub enum Hush {}
impl ::netlinker::Family for Hush {
    const NAME: &'static str = "hush";
    const VERSION: u8 = 1;
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "echo",
            command: 1,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "mute",
            command: 2,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Debug, PartialEq)]
pub struct Echo {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Echo {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => id.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "hush",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { id: id.required()? })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Mute {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Mute {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => id.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "hush",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { id: id.required()? })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct EchoRequest {
    pub id: u32,
}
impl ::netlinker::Encode for EchoRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for EchoRequest {
    type Family = Hush;
    type Reply<'r> = Echo;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for EchoRequest {
    const ACK: bool = false;
}
#[derive(Clone, Debug, PartialEq)]
pub struct MuteRequest {
    pub id: u32,
}
impl ::netlinker::Encode for MuteRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for MuteRequest {
    type Family = Hush;
    type Reply<'r> = Mute;
    const COMMAND: u8 = 2;
}
impl ::netlinker::Do for MuteRequest {
    const ACK: bool = false;
}
pub struct HushClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> HushClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn echo(
        &mut self,
        request: &EchoRequest,
    ) -> ::core::result::Result<Echo, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn mute(
        &mut self,
        request: &MuteRequest,
    ) -> ::core::result::Result<Mute, ::netlinker::Error> {
        self.inner.call(request).await
    }
}
