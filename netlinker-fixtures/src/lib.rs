//! The sample family `gadget` (`gadget/gadget.yaml`), its generated code in
//! four forms, a sample device record, and payloads to decode with it. A
//! second family `beacon` (`beacon/beacon.yaml`) lets one client talk to two
//! families. A third family `nlctrl` (`nlctrl/nlctrl.yaml`) is the controller
//! that each Linux kernel has, for the tests over a real socket.
//! `tests/fresh.rs` keeps the generated files equal to the generator output.
//! `datagram` builds raw netlink datagrams by hand, so the tests check the
//! framing of the runtime against an independent copy of the ABI.

mod count;
pub mod datagram;
mod payload;
mod peers;
mod port;
mod sample;

pub use count::Count;
pub use payload::{attributes, encoded, one, raw};
pub use peers::{Step, peers, step, steps};
pub use port::Port;
pub use sample::device;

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

pub mod nlctrl {
    include!("../nlctrl/nlctrl.rs");
}
