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
        ::netlinker::Operation {
            name: "mark",
            command: 3,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "show",
            command: 4,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "sample",
            command: 5,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "blob",
            command: 6,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "bulk",
            command: 7,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "twice",
            command: 8,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "list",
            command: 9,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Debug, PartialEq)]
pub struct Echo {
    pub id: u32,
    pub flags: u16,
    pub marked: u16,
}
impl<'a> ::netlinker::Decode<'a> for Echo {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        let mut flags = ::netlinker::Slot::new("hush", "flags");
        let mut marked = ::netlinker::Slot::new("hush", "marked");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                3 => flags.put(attr.u16())?,
                4 => marked.put(attr.u16())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "hush",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            flags: flags.required()?,
            marked: marked.required()?,
        })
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
                2 => id.put(attr.u32())?,
                1 => {}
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
#[derive(Clone, Debug, PartialEq)]
pub struct Show<'a> {
    pub id: u32,
    pub note: ::core::option::Option<&'a str>,
    pub peer: ::core::option::Option<Peer>,
    pub tag: ::std::vec::Vec<u32>,
    pub peers: ::std::vec::Vec<Peer>,
    pub hosts: ::std::vec::Vec<Peer>,
}
impl<'a> ::netlinker::Decode<'a> for Show<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        let mut note = ::netlinker::Slot::new("hush", "note");
        let mut peer = ::netlinker::Slot::new("hush", "peer");
        let mut tag = ::netlinker::List::new("hush", "tag");
        let mut peers = ::netlinker::List::new("hush", "peers");
        let mut hosts = ::netlinker::List::new("hush", "hosts");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                7 => note.put(attr.str())?,
                8 => peer.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?)?,
                9 => tag.put(attr.u32())?,
                10 => peers.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?),
                11 => hosts.set(<Peer as ::netlinker::Decode>::decode(attr.bytes())?),
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "hush",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            note: note.optional(),
            peer: peer.optional(),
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
pub struct Blob<'a> {
    pub id: u32,
    pub data: &'a [u8],
}
impl<'a> ::netlinker::Decode<'a> for Blob<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        let mut data = ::netlinker::Slot::new("hush", "data");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                6 => data.set(attr.bytes())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "hush",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            data: data.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bulk<'a> {
    pub id: u32,
    pub data: &'a [u8],
}
impl<'a> ::netlinker::Decode<'a> for Bulk<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        let mut data = ::netlinker::Slot::new("hush", "data");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                6 => data.set(attr.bytes())?,
                1 => {}
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "hush",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self {
            id: id.required()?,
            data: data.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Twice {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Twice {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                1 => {}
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
pub struct List {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for List {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("hush", "id");
        for attr in ::netlinker::Attrs::new("hush", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                1 => {}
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
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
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
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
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
#[derive(Clone, Debug, PartialEq)]
pub struct MarkRequest {
    pub id: u32,
}
impl ::netlinker::Encode for MarkRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for MarkRequest {
    type Family = Hush;
    type Reply<'r> = ();
    const COMMAND: u8 = 3;
}
impl ::netlinker::Do for MarkRequest {}
#[derive(Clone, Debug, PartialEq)]
pub struct ShowRequest {
    pub id: u32,
}
impl ::netlinker::Encode for ShowRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for ShowRequest {
    type Family = Hush;
    type Reply<'r> = Show<'r>;
    const COMMAND: u8 = 4;
}
impl ::netlinker::Do for ShowRequest {
    const ACK: bool = false;
}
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
    type Family = Hush;
    type Reply<'r> = Sample<'r>;
    const COMMAND: u8 = 5;
}
impl ::netlinker::Do for SampleRequest {
    const ACK: bool = false;
}
#[derive(Clone, Debug, PartialEq)]
pub struct BlobRequest {
    pub id: u32,
    pub size: u32,
}
impl ::netlinker::Encode for BlobRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::netlinker::put(buf, 5, &self.size.to_ne_bytes())
            .map_err(|e| e.at("hush", "size"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for BlobRequest {
    type Family = Hush;
    type Reply<'r> = Blob<'r>;
    const COMMAND: u8 = 6;
}
impl ::netlinker::Do for BlobRequest {
    const ACK: bool = false;
}
#[derive(Clone, Debug, PartialEq)]
pub struct BulkRequest {
    pub id: u32,
    pub size: u32,
}
impl ::netlinker::Encode for BulkRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::netlinker::put(buf, 5, &self.size.to_ne_bytes())
            .map_err(|e| e.at("hush", "size"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for BulkRequest {
    type Family = Hush;
    type Reply<'r> = Bulk<'r>;
    const COMMAND: u8 = 7;
}
impl ::netlinker::Do for BulkRequest {
    const ACK: bool = false;
}
#[derive(Clone, Debug, PartialEq)]
pub struct TwiceRequest {
    pub id: u32,
}
impl ::netlinker::Encode for TwiceRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("hush", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for TwiceRequest {
    type Family = Hush;
    type Reply<'r> = Twice;
    const COMMAND: u8 = 8;
}
impl ::netlinker::Do for TwiceRequest {
    const ACK: bool = false;
}
#[derive(Clone, Debug, PartialEq)]
pub struct ListRequest;
impl ::netlinker::Encode for ListRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for ListRequest {
    type Family = Hush;
    type Reply<'r> = List;
    const COMMAND: u8 = 9;
}
impl ::netlinker::Dump for ListRequest {}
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
    pub async fn mark(
        &mut self,
        request: &MarkRequest,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn show(
        &mut self,
        request: &ShowRequest,
    ) -> ::core::result::Result<Show<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn sample(
        &mut self,
    ) -> ::core::result::Result<Sample<'_>, ::netlinker::Error> {
        self.inner.call(&SampleRequest).await
    }
    pub async fn blob(
        &mut self,
        request: &BlobRequest,
    ) -> ::core::result::Result<Blob<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn bulk(
        &mut self,
        request: &BulkRequest,
    ) -> ::core::result::Result<Bulk<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn twice(
        &mut self,
        request: &TwiceRequest,
    ) -> ::core::result::Result<Twice, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn list_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, ListRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&ListRequest).await
    }
}
