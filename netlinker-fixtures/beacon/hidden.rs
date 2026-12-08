pub(crate) enum Beacon {}
impl ::netlinker::Family for Beacon {
    const NAME: &'static str = "beacon";
    const VERSION: u8 = 3;
    const OPERATIONS: &'static [::netlinker::Operation] = &[
        ::netlinker::Operation {
            name: "flash",
            command: 1,
            kind: ::netlinker::OperationKind::Do,
            permission: ::netlinker::Permission::None,
        },
    ];
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FlashRequest {
    pub(crate) id: u32,
}
impl ::netlinker::Encode for FlashRequest {
    fn encode(
        &self,
        buf: &mut ::std::vec::Vec<u8>,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        ::netlinker::put(buf, 1, &self.id.to_ne_bytes())
            .map_err(|e| e.at("signal", "id"))?;
        ::core::result::Result::Ok(())
    }
}
impl ::netlinker::Request for FlashRequest {
    type Family = Beacon;
    type Reply<'r> = ();
    const COMMAND: u8 = 1;
}
impl ::netlinker::Do for FlashRequest {}
pub(crate) struct BeaconClient<'c, T> {
    inner: &'c mut ::netlinker::Client<T>,
}
impl<'c, T: ::netlinker::Transport> BeaconClient<'c, T> {
    pub(crate) fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
        Self { inner }
    }
    pub(crate) async fn flash(
        &mut self,
        request: &FlashRequest,
    ) -> ::core::result::Result<(), ::netlinker::Error> {
        self.inner.call(request).await
    }
}
