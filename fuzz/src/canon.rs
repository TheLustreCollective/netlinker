//! One text for a record of the `stock` family, written the same way by the
//! C glue (`c/glue.c`): each present field in set order as `name=value;`,
//! numbers in decimal, a string as `s` and the hex of its bytes, a binary as
//! `b` and hex, a nest as `{...}`, each item of a list as its own field.
//! A C string ends at its first NUL; the Rust text marks the bytes that it
//! cuts there with `~`.

use crate::stock::{
    Bin, Flags, Get, Lists, Optionals, Orders, Owner, Owners, Route, Routes, Shelf, State, States,
    Texts, Varied, Widths, Wire,
};
use std::fmt::Write;

pub trait Canon {
    fn canon(&self, name: &str, out: &mut String);
}

pub trait Record {
    fn fields(&self, out: &mut String);
}

/// The text of a whole record, as the C glue writes it.
pub fn text(x: &impl Record) -> String {
    let mut out = String::new();

    x.fields(&mut out);

    out
}

fn hex(out: &mut String, mark: &str, xs: &[u8]) {
    out.push_str(mark);

    for x in xs {
        _ = write!(out, "{x:02x}");
    }
}

macro_rules! numbers {
    ($($t:ty),*) => {
        $(
            impl Canon for $t {
                fn canon(&self, name: &str, out: &mut String) {
                    _ = write!(out, "{name}={self};");
                }
            }
        )*
    };
}

numbers!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Canon for bool {
    fn canon(&self, name: &str, out: &mut String) {
        if *self {
            _ = write!(out, "{name}=1;");
        }
    }
}

impl Canon for State {
    fn canon(&self, name: &str, out: &mut String) {
        u8::from(*self).canon(name, out);
    }
}

impl Canon for &str {
    fn canon(&self, name: &str, out: &mut String) {
        let (kept, cut) = self
            .split_once('\0')
            .map_or((*self, false), |(x, _)| (x, true));

        _ = write!(out, "{name}=");
        hex(out, "s", kept.as_bytes());

        if cut {
            out.push('~');
        }

        out.push(';');
    }
}

impl Canon for &[u8] {
    fn canon(&self, name: &str, out: &mut String) {
        _ = write!(out, "{name}=");
        hex(out, "b", self);
        out.push(';');
    }
}

impl<T: Canon> Canon for Option<T> {
    fn canon(&self, name: &str, out: &mut String) {
        if let Some(x) = self {
            x.canon(name, out);
        }
    }
}

impl<T: Canon> Canon for Vec<T> {
    fn canon(&self, name: &str, out: &mut String) {
        for x in self {
            x.canon(name, out);
        }
    }
}

macro_rules! records {
    ($($t:ty { $($f:ident),* })*) => {
        $(
            impl Record for $t {
                fn fields(&self, out: &mut String) {
                    $(self.$f.canon(stringify!($f), out);)*
                }
            }

            impl Canon for $t {
                fn canon(&self, name: &str, out: &mut String) {
                    _ = write!(out, "{name}={{");
                    self.fields(out);
                    out.push_str("};");
                }
            }
        )*
    };
}

records! {
    Widths { small, half, id, size, delta, shift, offset, balance }
    Varied { count, change }
    States { state }
    Flags { id, live }
    Texts<'_> { name, blob }
    Orders { port, addr }
    Owner<'_> { uid, alias }
    Owners<'_> { id, owner }
    Optionals<'_> { note, weight, extra, parent }
    Wire { port }
    Route { wire, hops }
    Routes { route }
    Bin { id }
    Shelf { row, slot, bin }
    Lists<'_> { tag, label, shelf }
    Get<'_> { id, name, tag }
}
