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

    attrs
        .iter()
        .enumerate()
        .try_fold(vec![], |mut out, (at, x)| {
            let later = attrs.iter().skip(at + 1).any(|y| y.kind() == x.kind());

            let bytes = match kind(set, x.kind()) {
                Kind::Leaf | Kind::Nest(_) if later => return Ok(out),
                Kind::Leaf | Kind::Nest(Set::Leaves) | Kind::List(Set::Leaves) => {
                    x.bytes().to_vec()
                }
                Kind::Nest(inner) | Kind::List(inner) => view(inner, x.bytes())?,
            };

            put(&mut out, x.kind(), &bytes).map_err(|e| e.at("view", "attr"))?;

            Ok(out)
        })
}

#[cfg(test)]
mod tests {
    use super::c_view;

    #[test]
    fn the_c_view_keeps_the_last_copy_of_a_leaf() {
        assert_eq!(
            c_view(&[5, 0, 1, 0, 7, 0, 0, 0, 5, 0, 1, 0, 8, 0, 0, 0]),
            [5, 0, 1, 0, 8, 0, 0, 0]
        );
    }

    #[test]
    fn the_c_view_keeps_each_copy_in_a_list() {
        assert_eq!(
            c_view(&[8, 0, 24, 0, 4, 0, 1, 0, 8, 0, 24, 0, 4, 0, 2, 0]),
            [8, 0, 24, 0, 4, 0, 1, 0, 8, 0, 24, 0, 4, 0, 2, 0]
        );
    }

    #[test]
    fn the_c_view_of_bytes_that_are_not_attributes_is_the_bytes() {
        assert_eq!(c_view(&[1]), [1]);
    }
}
