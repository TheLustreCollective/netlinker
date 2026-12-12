use crate::text::{
    tests::{
        attr,
        thermostat::{after_lookup, head, sample, sent_error, span, specs, thermostat},
    },
    to_capture, to_text,
};
use insta::assert_snapshot;
use netlinker_fixtures::capture::{RECEIVED, SENT};
use test_case::test_case;

const READ: u8 = 1;
const AIM: u8 = 2;
const PROBE: u8 = 4;
const SCAN: u8 = 5;

fn setting(mode: u8, zones: u8, label: &[u8; 6]) -> Vec<u8> {
    [
        &[mode, zones, 0, 0][..],
        label,
        b"den\0",
        &[0xde, 0xad, 0xbe, 0xef],
        &span(-5, 25),
    ]
    .concat()
}

fn reply(body: &[&[u8]]) -> Vec<u8> {
    after_lookup(&[(RECEIVED, thermostat(READ, 0, body))])
}

fn each_width() -> Vec<u8> {
    reply(&[&head(3), &attr(1, &sample())])
}

fn names_strings_and_a_struct_inside() -> Vec<u8> {
    reply(&[&head(3), &attr(2, &setting(1, 0b101, b"hall\0\0"))])
}

fn the_header_of_the_operation() -> Vec<u8> {
    let aim = thermostat(
        AIM,
        1,
        &[&span(-40, 40), &attr(2, &setting(2, 0b010, b"attic\0"))],
    );

    after_lookup(&[(SENT, aim)])
}

fn a_struct_that_holds_itself() -> Vec<u8> {
    reply(&[&head(3), &attr(3, &[9])])
}

fn a_struct_too_short() -> Vec<u8> {
    let mut x = sample();

    x.pop();

    reply(&[&head(3), &attr(1, &x)])
}

fn a_struct_too_long() -> Vec<u8> {
    reply(&[&head(3), &attr(1, &[&sample()[..], &[0]].concat())])
}

fn a_value_with_no_name() -> Vec<u8> {
    reply(&[&head(3), &attr(2, &setting(9, 0b1001, b"hall\0\0"))])
}

fn a_string_with_bytes_after_its_end() -> Vec<u8> {
    reply(&[&head(3), &attr(2, &setting(1, 1, b"ha\0ll\0"))])
}

fn a_string_that_is_no_utf8() -> Vec<u8> {
    reply(&[&head(3), &attr(2, &setting(1, 1, b"\xffall\0\0"))])
}

fn a_header_with_no_layout() -> Vec<u8> {
    after_lookup(&[(SENT, thermostat(SCAN, 1, &[&[1, 2, 3, 4]]))])
}

fn a_header_that_does_not_decode() -> Vec<u8> {
    after_lookup(&[(SENT, thermostat(PROBE, 1, &[&setting(1, 1, b"ha\0ll\0")]))])
}

fn a_header_too_short() -> Vec<u8> {
    reply(&[&[0, 3]])
}

#[test]
fn a_struct_with_each_integer_width_shows_by_member() {
    assert_snapshot!(to_text(&each_width(), &specs()).unwrap());
}

#[test]
fn a_struct_with_names_strings_bytes_and_a_struct_inside_shows_by_member() {
    assert_snapshot!(to_text(&names_strings_and_a_struct_inside(), &specs()).unwrap());
}

#[test]
fn the_fixed_header_of_an_operation_comes_before_the_one_of_the_family() {
    assert_snapshot!(to_text(&the_header_of_the_operation(), &specs()).unwrap());
}

#[test]
fn a_struct_that_holds_itself_gives_bytes_at_the_last_depth() {
    assert_snapshot!(to_text(&a_struct_that_holds_itself(), &specs()).unwrap());
}

#[test]
fn a_struct_too_short_stays_raw() {
    assert_snapshot!(to_text(&a_struct_too_short(), &specs()).unwrap());
}

#[test]
fn a_struct_too_long_stays_raw() {
    assert_snapshot!(to_text(&a_struct_too_long(), &specs()).unwrap());
}

#[test]
fn a_member_value_with_no_name_shows_as_its_number() {
    assert_snapshot!(to_text(&a_value_with_no_name(), &specs()).unwrap());
}

#[test]
fn a_string_member_with_bytes_after_its_end_stays_raw() {
    assert_snapshot!(to_text(&a_string_with_bytes_after_its_end(), &specs()).unwrap());
}

#[test]
fn a_string_member_that_is_no_utf8_stays_raw() {
    assert_snapshot!(to_text(&a_string_that_is_no_utf8(), &specs()).unwrap());
}

#[test]
fn a_fixed_header_with_no_layout_leaves_the_message_raw() {
    assert_snapshot!(to_text(&a_header_with_no_layout(), &specs()).unwrap());
}

#[test]
fn a_fixed_header_that_does_not_decode_leaves_the_message_raw() {
    assert_snapshot!(to_text(&a_header_that_does_not_decode(), &specs()).unwrap());
}

#[test]
fn a_header_for_a_fixed_header_with_no_layout_is_an_error() {
    assert_eq!(
        sent_error("scan", "header: { tag: a }"),
        "entry 1, message 1, ``: unknown key header"
    );
}

#[test]
fn a_fixed_header_too_short_leaves_the_message_raw() {
    assert_snapshot!(to_text(&a_header_too_short(), &specs()).unwrap());
}

#[test_case(each_width() ; "each width")]
#[test_case(names_strings_and_a_struct_inside() ; "names strings and a struct inside")]
#[test_case(the_header_of_the_operation() ; "the header of the operation")]
#[test_case(a_struct_that_holds_itself() ; "a struct that holds itself")]
#[test_case(a_struct_too_short() ; "a struct too short")]
#[test_case(a_struct_too_long() ; "a struct too long")]
#[test_case(a_value_with_no_name() ; "a value with no name")]
#[test_case(a_string_with_bytes_after_its_end() ; "a string with bytes after its end")]
#[test_case(a_string_that_is_no_utf8() ; "a string that is no utf8")]
#[test_case(a_header_too_short() ; "a header too short")]
#[test_case(a_header_with_no_layout() ; "a header with no layout")]
#[test_case(a_header_that_does_not_decode() ; "a header that does not decode")]
fn a_fixed_layout_turns_back_into_its_bytes(x: Vec<u8>) {
    let specs = specs();

    assert_eq!(
        to_capture(&to_text(&x, &specs).unwrap(), &specs).unwrap(),
        x
    );
}

const SPAN: &str = "header: { low: 1, high: 2 }";

#[test_case("header: { low: 1 }", "entry 1, message 1, `header`: no key `high`" ; "a missing member")]
#[test_case("header: { low: 1, high: 2, fan: 3 }", "entry 1, message 1, `header`: unknown key fan" ; "an unknown member")]
#[test_case("header: { low: 1, high: 40000 }", "entry 1, message 1, `header.high`: 40000 is out of range for s16" ; "a member out of range")]
#[test_case("header: [ 1, 2 ]", "entry 1, message 1, `header`: expected a mapping" ; "a header that is no mapping")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: \"00\", label: a, room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.pad`: the value has 1 bytes; its fixed length is 2 bytes" ; "bytes shorter than their fixed length")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: \"000000\", label: a, room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.pad`: the value has 3 bytes; its fixed length is 2 bytes" ; "bytes longer than their fixed length")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: \"0000\", label: \"a\\x00b\", room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.label`: a zero byte at 1 inside the string" ; "a zero byte inside a string member")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: \"0000\", label: a, room: kitchen, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.room`: 7 bytes do not fit in 4 bytes" ; "a string member too long")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: \"0000\", label: a, room: b, serial: \"00000000\", span: 4 } } ]", "entry 1, message 1, `attributes.setting.span`: expected a mapping" ; "a struct inside that is no mapping")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: warm, zones: [], pad: \"0000\", label: a, room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.mode`: definition `mode` has no entry `warm`" ; "a member name that the enum does not have")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: [ 1 ], zones: [], pad: \"0000\", label: a, room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.mode`: expected an integer or an entry name" ; "an enum member that is a list")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: 5, label: a, room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.pad`: expected a string" ; "a bytes member that is a number")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [], pad: \"0000\", label: a, room: 5, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.room`: expected a string" ; "a string member that is a number")]
#[test_case("{SPAN}, attributes: [ { setting: { mode: heat, zones: [ garage ], pad: \"0000\", label: a, room: b, serial: \"00000000\", span: { low: 1, high: 2 } } } ]", "entry 1, message 1, `attributes.setting.zones`: definition `zones` has no entry `garage`" ; "a member flag that the flags do not have")]
fn a_wrong_fixed_layout_is_an_error_at_its_place(body: &str, outcome: &str) {
    assert_eq!(sent_error("aim", &body.replace("{SPAN}", SPAN)), outcome);
}
