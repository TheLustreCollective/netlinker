use netlinker::Error;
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
