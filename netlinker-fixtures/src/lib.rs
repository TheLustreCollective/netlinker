//! The sample family `gadget` (`gadget/gadget.yaml`), its generated code in
//! three forms, a sample device record, and payloads to decode with it.
//! `tests/fresh.rs` keeps the generated files equal to the generator output.

mod payload;
mod port;
mod sample;

pub use payload::{attributes, encoded, one, raw};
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
