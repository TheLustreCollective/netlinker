//! A C reader keeps the last copy of a repeated attribute and never reads the
//! copies before it; a Rust reader reads each copy and then refuses the
//! repeat. The C view of a `stock` payload drops those earlier copies, so the
//! two readers see the same attributes.

use netlinker::{Attrs, Error, put};

#[derive(Clone, Copy)]
enum Set {
    Item,
    Owner,
    Route,
    Shelf,
    Counter,
    Leaves,
}

enum Kind {
    Leaf,
    Nest(Set),
    List(Set),
}

fn kind(set: Set, attr: u16) -> Kind {
    match (set, attr) {
        (Set::Item, 18 | 22) => Kind::Nest(Set::Owner),
        (Set::Item, 23) => Kind::Nest(Set::Route),
        (Set::Item, 24 | 25) | (Set::Shelf, 2) => Kind::List(Set::Leaves),
        (Set::Item, 26) => Kind::List(Set::Shelf),
        (Set::Item, 27) => Kind::List(Set::Counter),
        (Set::Route, 1) => Kind::Nest(Set::Leaves),
        (Set::Shelf, 3) => Kind::List(Set::Leaves),
        _ => Kind::Leaf,
    }
}

/// The attributes of `payload` that a C reader of the `stock` family reads,
/// or `payload` as it is when it is not a well-formed set of attributes.
pub fn c_view(payload: &[u8]) -> Vec<u8> {
    view(Set::Item, payload).unwrap_or_else(|_| payload.to_vec())
}

fn view(set: Set, payload: &[u8]) -> Result<Vec<u8>, Error> {
    let attrs = Attrs::new("view", payload).collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![];

    for (at, x) in attrs.iter().enumerate() {
        let later = attrs.iter().skip(at + 1).any(|y| y.kind() == x.kind());

        let bytes = match kind(set, x.kind()) {
            Kind::Leaf if later => continue,
            Kind::Nest(_) if later => continue,
            Kind::Leaf | Kind::Nest(Set::Leaves) | Kind::List(Set::Leaves) => x.bytes().to_vec(),
            Kind::Nest(inner) | Kind::List(inner) => view(inner, x.bytes())?,
        };

        put(&mut out, x.kind(), &bytes).map_err(|e| e.at("view", "attr"))?;
    }

    Ok(out)
}
