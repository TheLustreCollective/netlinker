//! The Rust reader reads the C view, not the payload, because C keeps only the
//! last copy of a repeated attribute.

use crate::{
    c::stock_text,
    canon::{Record, text},
};
use netlinker::{Decode, Error};

#[derive(Debug, PartialEq)]
pub enum Disagreement {
    Text { rust: String, c: String },
    CRefuses(String),
    RustRefuses(Error),
}

/// The C reader leaves some checks to its caller and checks copies that the C
/// view drops, so only those differences pass; see the fuzz README.
pub fn agree(
    rust: Result<String, Error>,
    c: Option<String>,
    refused: impl FnOnce() -> bool,
) -> Result<(), Disagreement> {
    match (rust, c) {
        (Ok(rust), Some(c)) if rust != c => Err(Disagreement::Text { rust, c }),
        (Ok(rust), None) if !refused() => Err(Disagreement::CRefuses(rust)),
        (Err(x), Some(_))
            if !matches!(
                x,
                Error::Missing { .. }
                    | Error::Duplicate { .. }
                    | Error::Refused { .. }
                    | Error::Unknown { .. }
                    | Error::Utf8 { .. }
            ) =>
        {
            Err(Disagreement::RustRefuses(x))
        }
        _ => Ok(()),
    }
}

pub fn diff<'a, T: Decode<'a> + Record>(
    command: u8,
    payload: &'a [u8],
    view: &'a [u8],
) -> Result<(), Disagreement> {
    agree(
        T::decode(view).map(|x| text(&x)),
        stock_text(command, payload),
        || T::decode(payload).is_err(),
    )
}

#[cfg(test)]
mod tests {
    use super::{Disagreement, agree, diff};
    use crate::stock::Widths;
    use netlinker::Error;

    const UNKNOWN: Error = Error::Unknown {
        set: "item",
        kind: 99,
    };

    const SHORT: Error = Error::Truncated {
        set: "item",
        need: 4,
        have: 1,
    };

    #[test]
    fn one_text_agrees() {
        assert_eq!(agree(Ok("a".into()), Some("a".into()), || false), Ok(()));
    }

    #[test]
    fn two_texts_disagree() {
        assert_eq!(
            agree(Ok("a".into()), Some("b".into()), || false),
            Err(Disagreement::Text {
                rust: "a".into(),
                c: "b".into()
            })
        );
    }

    #[test]
    fn a_c_refusal_of_a_payload_that_rust_refuses_agrees() {
        assert_eq!(agree(Ok("a".into()), None, || true), Ok(()));
    }

    #[test]
    fn a_c_refusal_of_a_payload_that_rust_reads_disagrees() {
        assert_eq!(
            agree(Ok("a".into()), None, || false),
            Err(Disagreement::CRefuses("a".into()))
        );
    }

    #[test]
    fn a_rust_refusal_of_a_check_that_c_leaves_agrees() {
        assert_eq!(agree(Err(UNKNOWN), Some("a".into()), || false), Ok(()));
    }

    #[test]
    fn a_rust_refusal_of_a_check_that_c_makes_disagrees() {
        assert_eq!(
            agree(Err(SHORT), Some("a".into()), || false),
            Err(Disagreement::RustRefuses(SHORT))
        );
    }

    #[test]
    fn both_readers_agree_on_an_empty_reply() {
        assert_eq!(diff::<Widths>(1, &[], &[]), Ok(()));
    }
}
