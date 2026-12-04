//! The sample family `gadget` (`gadget/gadget.yaml`), its generated code in
//! three forms, and payloads to decode with it. `tests/fresh.rs` keeps the
//! generated files equal to the generator output.

mod payload;
mod port;

pub use payload::{get, one, raw, stat};
pub use port::Port;

pub mod strict {
    include!("../gadget/strict.rs");
}

pub mod lenient {
    include!("../gadget/lenient.rs");
}

pub mod tuned {
    include!("../gadget/tuned.rs");
}
