pub enum Nlctrl {}
impl ::netlinker::Family for Nlctrl {
    const NAME: &'static str = "nlctrl";
    const VERSION: u8 = 2;
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "getfamily",
            command: 3,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
        ::netlinker::Operation {
            name: "getfamily",
            command: 3,
            kind: ::netlinker::OperationKind::Dump,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Debug, PartialEq)]
pub struct Getfamily<'a> {
    pub family_id: u16,
    pub family_name: &'a str,
    pub version: u32,
}
impl<'a> ::netlinker::Decode<'a> for Getfamily<'a> {
    fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
        let mut family_id = ::netlinker::Slot::new("ctrl-attrs", "family-id");
        let mut family_name = ::netlinker::Slot::new("ctrl-attrs", "family-name");
        let mut version = ::netlinker::Slot::new("ctrl-attrs", "version");
        for attr in ::netlinker::Attrs::new("ctrl-attrs", payload) {
            let attr = attr?;
            match attr.kind() {
                1 => family_id.put(attr.u16())?,
                2 => family_name.put(attr.str())?,
                3 => version.put(attr.u32())?,
                _ => {}
            }
        }
        ::core::result::Result::Ok(Self {
            family_id: family_id.required()?,
            family_name: family_name.required()?,
            version: version.required()?,
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct GetfamilyDoRequest<'a> {
    pub family_name: &'a str,
}
impl ::netlinker::Encode for GetfamilyDoRequest<'_> {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put_str(buf, 2, self.family_name)
            .map_err(|e| e.at("ctrl-attrs", "family-name"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetfamilyDoRequest<'_> {
    type Family = Nlctrl;
    type Reply<'r> = Getfamily<'r>;
    const COMMAND: u8 = 3;
}
impl ::netlinker::Do for GetfamilyDoRequest<'_> {
    const ACK: bool = false;
}
#[derive(Clone, Debug, PartialEq)]
pub struct GetfamilyDumpRequest;
impl ::netlinker::Encode for GetfamilyDumpRequest {
    fn encode(
        &self,
        _: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for GetfamilyDumpRequest {
    type Family = Nlctrl;
    type Reply<'r> = Getfamily<'r>;
    const COMMAND: u8 = 3;
}
impl ::netlinker::Dump for GetfamilyDumpRequest {}
pub struct NlctrlClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> NlctrlClient<'c, T> {
    pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub async fn getfamily(
        &mut self,
        request: &GetfamilyDoRequest<'_>,
    ) -> ::core::result::Result<Getfamily<'_>, ::netlinker::Error> {
        self.inner.call(request).await
    }
    pub async fn getfamily_dump(
        &mut self,
    ) -> ::core::result::Result<
        ::netlinker::Replies<'_, T, GetfamilyDumpRequest>,
        ::netlinker::Error,
    > {
        self.inner.dump(&GetfamilyDumpRequest).await
    }
}
