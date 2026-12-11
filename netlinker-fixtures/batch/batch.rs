pub enum Batch {}
impl ::netlinker::Family for Batch {
    const NAME: &'static str = "batch";
    const VERSION: u8 = 1;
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
            name: "put",
            command: 2,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Debug, PartialEq)]
pub struct Get {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Get {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("target", "id");
        for attr in ::netlinker::Attrs::new("target", payload) {
            let attr = attr?;
            match attr.kind() {
                2 => id.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "target",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { id: id.required()? })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Inner {
    pub id: u32,
}
impl<'a> ::netlinker::Decode<'a> for Inner {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut id = ::netlinker::Slot::new("inner", "id");
        for attr in ::netlinker::Attrs::new("inner", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => id.put(attr.u32())?,
                kind => {
                    return ::core::result::Result::Err(::netlinker::Error::Unknown {
                        set: "inner",
                        kind,
                    });
                }
            }
        }
        ::core::result::Result::Ok(Self { id: id.required()? })
    }
}
impl ::netlinker::Encode for Inner {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.id.to_ne_bytes())
            .map_err(|e| e.at("inner", "id"))?;
        ::core::result::Result::Ok(())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct GetRequest<'a> {
    pub name: ::std::vec::Vec<&'a str>,
}
impl ::netlinker::Encode for GetRequest<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        for x in self.name.iter().copied() {
            ::netlinker::put_str(buf, 1, x).map_err(|e| e.at("target", "name"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetRequest<'_> {
    type Family = Batch;
    type Reply<'r> = Get;
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for GetRequest<'_> {
    const ACK: bool = false;
}
impl ::netlinker::Dump for GetRequest<'_> {}
#[derive(Clone, Debug, PartialEq)]
pub struct PutRequest<'a> {
    pub name: ::std::vec::Vec<&'a str>,
    pub id: u32,
    pub port: u16,
    pub addr: u32,
    pub flag: bool,
    pub label: &'a str,
    pub blob: &'a [u8],
    pub inner: Inner,
    pub tags: ::std::vec::Vec<u32>,
    pub inners: ::std::vec::Vec<Inner>,
}
impl ::netlinker::Encode for PutRequest<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        for x in self.name.iter().copied() {
            ::netlinker::put_str(buf, 1, x).map_err(|e| e.at("target", "name"))?;
        }
        ::netlinker::put(buf, 2, &self.id.to_ne_bytes())
            .map_err(|e| e.at("target", "id"))?;
        ::netlinker::put(buf, 3, &self.port.to_be_bytes())
            .map_err(|e| e.at("target", "port"))?;
        ::netlinker::put(buf, 4, &self.addr.to_be_bytes())
            .map_err(|e| e.at("target", "addr"))?;
        if self.flag {
            ::netlinker::put(buf, 5, &[]).map_err(|e| e.at("target", "flag"))?;
        }
        ::netlinker::put_str(buf, 6, self.label).map_err(|e| e.at("target", "label"))?;
        ::netlinker::put(buf, 7, self.blob).map_err(|e| e.at("target", "blob"))?;
        let nest = ::netlinker::Nest::begin(buf, 8);
        ::netlinker::Encode::encode(&self.inner, buf)?;
        nest.end(buf).map_err(|e| e.at("target", "inner"))?;
        for x in self.tags.iter().copied() {
            ::netlinker::put(buf, 9, &x.to_ne_bytes())
                .map_err(|e| e.at("target", "tags"))?;
        }
        for x in &self.inners {
            let nest = ::netlinker::Nest::begin(buf, 10);
            ::netlinker::Encode::encode(x, buf)?;
            nest.end(buf).map_err(|e| e.at("target", "inners"))?;
        }
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for PutRequest<'_> {
    type Family = Batch;
    type Reply<'r> = ();
    const COMMAND: u8 = 2;
}
impl ::netlinker::Do for PutRequest<'_> {}
pub struct BatchClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> BatchClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn get(
        &mut self,
        request: &GetRequest<'_>,
    ) -> ::core::result::Result<Get, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn get_dump<'r>(
        &mut self,
        request: &GetRequest<'r>,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, GetRequest<'r>>,
        ::netlinker::Error,
    > {
        self.inner.dump(request).await
    }
    pub async fn put(
        &mut self,
        request: &PutRequest<'_>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        self.inner.call(request).await
    }
}
