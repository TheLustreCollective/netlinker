//! The sample family `gadget` (`gadget/gadget.yaml`), its generated code in
//! four forms, a sample device record, and payloads to decode with it. A
//! second family `beacon` (`beacon/beacon.yaml`) lets one client talk to two
//! families, and `beacon/hidden.rs` is the same family with crate visibility
//! in a private module, the way a crate that denies `unreachable_pub` uses it.
//! A third family `nlctrl` (`nlctrl/nlctrl.yaml`) is the controller
//! that each Linux kernel has, for the tests over a real socket.
//! The family `stock` is the spec of the reply writer tests of netlinker-c
//! (`netlinker-c/tests/reply/stock.yaml`), so they compare the C bytes with
//! this encoder.
//! The family `intake` exists so that the request reader tests of netlinker-c
//! read bytes that an independent encoder wrote, not bytes of their own.
//! The family `tally` is the spec of the kernel module test of netlinker-c
//! (`netlinker-c/tests/module/tally.yaml`), so its live tests talk to the
//! module with this client. The family `hush`
//! (`netlinker-c/tests/module/hush.yaml`) of the same module has no event, so
//! its live tests see a `do` with a reply that asks for no ACK.
//! The family `batch` is the spec of the request tests of
//! netlinker-c (`netlinker-c/tests/request.yaml`), so they compare the
//! requests of the two clients.
//! `tests/fresh.rs` keeps the generated files equal to the generator output.
//! `datagram` builds raw netlink datagrams by hand, so the tests check the
//! framing of the runtime against an independent copy of the ABI, and
//! `capture` writes captures the same way.

use netlinker::{Client, Error, Transport};

pub mod capture;
mod count;
pub mod datagram;
mod keys;
mod payload;
mod peers;
mod port;
mod sample;
mod scratch;

pub use count::Count;
pub use keys::{keys, setters};
pub use payload::{attributes, encoded, one, raw};
pub use peers::{Step, peers, step, steps};
pub use port::Port;
pub use sample::device;
pub use scratch::scratch;

pub mod strict {
    include!("../gadget/strict.rs");
}

pub mod lenient {
    include!("../gadget/lenient.rs");
}

pub mod tuned {
    include!("../gadget/tuned.rs");
}

pub mod decoded {
    include!("../gadget/decoded.rs");
}

pub mod beacon {
    include!("../beacon/beacon.rs");
}

mod hidden {
    include!("../beacon/hidden.rs");
}

/// Flashes the beacon through the generated code of the private module.
pub async fn flash<T: Transport>(client: &mut Client<T>, id: u32) -> Result<(), Error> {
    hidden::BeaconClient::new(client)
        .flash(&hidden::FlashRequest { id })
        .await
}

pub mod nlctrl {
    include!("../nlctrl/nlctrl.rs");
}

pub mod relay {
    include!("../relay/relay.rs");
}

pub mod stock {
    include!("../stock/stock.rs");
}

pub mod intake {
    include!("../intake/intake.rs");
}

pub mod tally {
    include!("../tally/tally.rs");
}

pub mod hush {
    include!("../hush/hush.rs");
}

pub mod batch {
    include!("../batch/batch.rs");
}
