use netlinker::{Decode, Error};
use netlinker_fixtures::relay::{Radio, Via, ViaOneOf, Wire};
use test_case::test_case;

const WIRE: Wire = Wire { port: 7 };
const RADIO: Radio<'static> = Radio { band: "high" };

#[test_case(Some(WIRE), None, Ok(ViaOneOf::Wire(WIRE)) ; "the first")]
#[test_case(None, Some(RADIO), Ok(ViaOneOf::Radio(RADIO)) ; "the last")]
#[test_case(None, None, Err(Error::OneOf { set: "via", present: 0 }) ; "none")]
#[test_case(Some(WIRE), Some(RADIO), Err(Error::OneOf { set: "via", present: 2 }) ; "two")]
fn a_one_of_record_converts_only_with_exactly_one_attribute(
    wire: Option<Wire>,
    radio: Option<Radio<'static>>,
    outcome: Result<ViaOneOf<'static>, Error>,
) {
    assert_eq!(ViaOneOf::try_from(Via { wire, radio }), outcome);
}

#[test_case(&[7, 0, 1, 0, b'h', b'i', 0, 0] ; "with its zero byte")]
#[test_case(&[6, 0, 1, 0, b'h', b'i', 0, 0] ; "without its zero byte")]
fn an_unterminated_ok_string_reads_with_or_without_its_zero_byte(payload: &[u8]) {
    assert_eq!(Radio::decode(payload), Ok(Radio { band: "hi" }));
}
