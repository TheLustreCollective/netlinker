use crate::text::{
    tests::{
        attr, nest, string,
        thermostat::{after_lookup, head, sample, sent_error, span, specs, thermostat},
    },
    to_capture, to_text,
};
use insta::assert_snapshot;
use netlinker_fixtures::capture::{SENT, capture};
use test_case::test_case;

const TUNE: u8 = 3;

fn tune(attrs: &[Vec<u8>]) -> Vec<u8> {
    after_lookup(&[(SENT, thermostat(TUNE, 1, &[&head(3), &attrs.concat()]))])
}

fn bitfield(value: u32, selector: u32) -> Vec<u8> {
    [value.to_ne_bytes(), selector.to_ne_bytes()].concat()
}

fn each_kind() -> Vec<u8> {
    tune(&[
        attr(1, &[0; 4]),
        attr(2, &bitfield(5, 7)),
        attr(4, &[]),
        string(5, "say \"hi\" \\ \u{1}\u{85}\u{fffe}"),
        attr(6, &[]),
        attr(7, &3_i32.to_ne_bytes()),
        attr(7, &(-1_i32).to_ne_bytes()),
        attr(8, &[4]),
        attr(19, &[1]),
    ])
}

fn each_kind_in_an_array() -> Vec<u8> {
    tune(&[
        nest(
            9,
            &[
                attr(0, &10_u32.to_ne_bytes()),
                attr(1, &20_u32.to_ne_bytes()),
            ],
        ),
        nest(
            10,
            &[
                attr(0, &5_u32.to_ne_bytes()),
                attr(1, &(1_u64 << 33).to_ne_bytes()),
            ],
        ),
        nest(11, &[attr(0, &[])]),
        nest(12, &[string(0, "porch")]),
        nest(13, &[attr(0, &[1, 2])]),
        nest(14, &[attr(0, &[0, 0])]),
        nest(15, &[attr(0, &bitfield(1, 3))]),
        nest(16, &[attr(0, &span(1, 2))]),
        nest(17, &[nest(0, &[attr(1, &sample())])]),
        nest(18, &[nest(0, &[nest(1, &[attr(1, &sample())])])]),
    ])
}

#[test]
fn each_kind_of_attribute_shows_by_name() {
    assert_snapshot!(to_text(&each_kind(), &specs()).unwrap());
}

#[test]
fn each_kind_of_attribute_in_an_array_shows_by_index() {
    assert_snapshot!(to_text(&each_kind_in_an_array(), &specs()).unwrap());
}

#[test_case(attr(1, &[0, 1]) ; "a pad that is not zero")]
#[test_case(attr(2, &[1, 0, 0]) ; "a bitfield too short for its value")]
#[test_case(attr(2, &[1, 0, 0, 0, 2, 0]) ; "a bitfield too short for its selector")]
#[test_case(attr(6, &[1]) ; "a flag with a payload")]
#[test_case(attr(3, &[0, 0, 0, 1]) ; "an integer with no text form")]
#[test_case(attr(20, &[1, 2]) ; "a struct whose length names a name")]
fn an_attribute_that_does_not_decode_stays_raw(x: Vec<u8>) {
    let raw: String = x.iter().map(|x| format!("{x:02x}")).collect();

    assert!(
        to_text(&tune(&[x]), &specs())
            .unwrap()
            .contains(&format!("\"{raw}\""))
    );
}

#[test]
fn a_variable_integer_of_a_wrong_width_stays_raw_in_its_array() {
    let x = tune(&[nest(10, &[attr(0, &[1, 2, 3])])]);

    assert_snapshot!(to_text(&x, &specs()).unwrap());
}

#[test_case(attr(1, &[0, 1]) ; "a pad that is not zero")]
#[test_case(attr(2, &[1, 0, 0]) ; "a bitfield too short for its value")]
#[test_case(attr(2, &[1, 0, 0, 0, 2, 0]) ; "a bitfield too short for its selector")]
#[test_case(attr(6, &[1]) ; "a flag with a payload")]
#[test_case(attr(3, &[0, 0, 0, 1]) ; "an integer with no text form")]
#[test_case(attr(20, &[1, 2]) ; "a struct whose length names a name")]
#[test_case(nest(10, &[attr(0, &[1, 2, 3])]) ; "a variable integer of a wrong width")]
fn a_raw_attribute_turns_back_into_its_bytes(x: Vec<u8>) {
    let x = tune(&[x]);

    let specs = specs();

    assert_eq!(
        to_capture(&to_text(&x, &specs).unwrap(), &specs).unwrap(),
        x
    );
}

#[test_case(each_kind() ; "each kind")]
#[test_case(each_kind_in_an_array() ; "each kind in an array")]
fn an_attribute_turns_back_into_its_bytes(x: Vec<u8>) {
    let specs = specs();

    assert_eq!(
        to_capture(&to_text(&x, &specs).unwrap(), &specs).unwrap(),
        x
    );
}

#[test]
fn a_flag_list_takes_a_number_beside_a_name() {
    let text = "netlinker-capture: 1\nfamilies:\n  thermostat: 30\nentries:\n  - sent:\n      - { family: thermostat, command: tune, seq: 1, header: { zone: 3, pad: \"0000\" }, attributes: [ { weight: [ 1, kitchen ] } ] }";

    assert_eq!(
        to_capture(text, &specs()).unwrap(),
        capture(&[(
            SENT,
            thermostat(TUNE, 0, &[&head(3), &attr(7, &3_i32.to_ne_bytes())]),
        )]),
    );
}

const HEAD: &str = "header: { zone: 3, pad: \"0000\" }, attributes:";

#[test_case("[ { alarm: false } ]", "entry 1, message 1, `attributes.alarm`: expected true" ; "a flag that is not true")]
#[test_case("[ { gap: x } ]", "entry 1, message 1, `attributes.gap`: expected an integer" ; "a pad that is no number")]
#[test_case("[ { gap: 70000 } ]", "entry 1, message 1, `attributes.gap`: 70000 is out of range for a pad length" ; "a pad too long")]
#[test_case("[ { mask: { value: 1 } } ]", "entry 1, message 1, `attributes.mask`: no key `selector`" ; "a bitfield without its selector")]
#[test_case("[ { mask: { value: 1, selector: 2, extra: 3 } } ]", "entry 1, message 1, `attributes.mask`: unknown key extra" ; "a bitfield with an unknown key")]
#[test_case("[ { mask: 1 } ]", "entry 1, message 1, `attributes.mask`: expected a mapping" ; "a bitfield that is no mapping")]
#[test_case("[ { wide: 1 } ]", "entry 1, message 1, `attributes.wide`: the spec gives attribute `wide` a kind that has no text form" ; "a variable integer in big endian")]
#[test_case("[ { lost: [] } ]", "entry 1, message 1, `attributes.lost`: the spec gives attribute `lost` a kind that has no text form" ; "an array of unused")]
#[test_case("[ { steps: [ { x: 1 } ] } ]", "entry 1, message 1, `attributes.steps.x`: expected an integer" ; "an index that is no number")]
#[test_case("[ { steps: [ { 20000: 1 } ] } ]", "entry 1, message 1, `attributes.steps.20000`: 20000 is out of range for an index" ; "an index too large")]
#[test_case("[ { weight: { a: 1 } } ]", "entry 1, message 1, `attributes.weight`: expected an integer or a list of flag names" ; "flags that are no list")]
#[test_case("[ { weight: [ [ 1 ] ] } ]", "entry 1, message 1, `attributes.weight`: expected a flag name or an integer" ; "a flag that is a list")]
#[test_case("[ { tag: x } ]", "entry 1, message 1, `attributes.tag`: expected an integer" ; "a name for a plain integer")]
#[test_case("[ { note: 5 } ]", "entry 1, message 1, `attributes.note`: expected a string" ; "a string that is a number")]
#[test_case("[ { blobs: [ { 0: xyz } ] } ]", "entry 1, message 1, `attributes.blobs.0`: `xyz` is not bytes in hex" ; "bytes that are no hex")]
#[test_case("[ { rooms: { sample: 1 } } ]", "entry 1, message 1, `attributes.rooms`: expected a list" ; "an array that is a mapping")]
#[test_case("[ { 5: 1 } ]", "entry 1, message 1, `attributes.5`: expected a string" ; "a name that is a number")]
#[test_case("[ { alarm: true, note: a } ]", "entry 1, message 1, `attributes`: expected a mapping with one key" ; "an item with two keys")]
#[test_case("[ zz ]", "entry 1, message 1, `attributes`: `zz` is not bytes in hex" ; "a raw item that is no hex")]
#[test_case("[ { odd: { tag: a } } ]", "entry 1, message 1, `attributes.odd`: the spec gives attribute `odd` a kind that has no text form" ; "a struct whose length names a name")]
#[test_case("[ { loads: [ { 0: x } ] } ]", "entry 1, message 1, `attributes.loads.0`: expected an integer" ; "a variable integer that is a name")]
#[test_case("[ { mask: { value: x, selector: 1 } } ]", "entry 1, message 1, `attributes.mask.value`: expected an integer" ; "a bitfield value that is a name")]
#[test_case("[ { mask: { value: 1, selector: x } } ]", "entry 1, message 1, `attributes.mask.selector`: expected an integer" ; "a bitfield selector that is a name")]
fn a_wrong_attribute_is_an_error_at_its_place(attributes: &str, outcome: &str) {
    assert_eq!(sent_error("tune", &format!("{HEAD} {attributes}")), outcome);
}
