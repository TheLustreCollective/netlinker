use crate::{
    spec::Spec,
    text::{
        tests::{ID, dump, family_and_policy, peer, specs, text},
        to_capture, to_text,
    },
};
use insta::assert_snapshot;
use netlinker_fixtures::{
    capture::{RECEIVED, SENT, capture},
    datagram::{ACK_TLVS, DONE, ERROR, REQUEST, message},
};
use test_case::test_case;

const NLCTRL: &str = include_str!("../nlctrl.yaml");

fn a_low_type() -> Vec<u8> {
    capture(&[(RECEIVED, message(1, 0, 1, &[1, 2, 3, 4]))])
}

fn a_generic_header_with_a_reserved_byte() -> Vec<u8> {
    dump(&[message(ID, 2, 1, &[&[3, 2, 0, 1][..], &peer("a")].concat())])
}

fn a_generic_header_cut_short() -> Vec<u8> {
    dump(&[message(ID, 2, 1, &[3, 2])])
}

fn padding_that_is_not_zero() -> Vec<u8> {
    let mut x = message(4, 0, 1, &[9]);

    x.splice(17.., [1, 2, 3]);

    capture(&[(RECEIVED, x)])
}

fn a_short_error() -> Vec<u8> {
    capture(&[(RECEIVED, message(ERROR, 0, 1, &[0, 0]))])
}

fn a_short_done() -> Vec<u8> {
    capture(&[(RECEIVED, message(DONE, 2, 1, &[0, 0]))])
}

fn request() -> Vec<u8> {
    message(4, REQUEST, 7, &[1])
}

fn an_error_with_its_whole_request() -> Vec<u8> {
    capture(&[(
        RECEIVED,
        message(ERROR, 0, 7, &[&[0; 4][..], &request()[..17]].concat()),
    )])
}

fn an_error_with_a_request_longer_than_the_message() -> Vec<u8> {
    capture(&[(
        RECEIVED,
        message(ERROR, 0, 7, &[&[0; 4][..], &request()[..16]].concat()),
    )])
}

fn an_ack_whose_tlvs_start_past_its_end() -> Vec<u8> {
    capture(&[(
        RECEIVED,
        message(
            ERROR,
            ACK_TLVS,
            7,
            &[&[0; 4][..], &request()[..17]].concat(),
        ),
    )])
}

fn a_control_message_shorter_than_its_header() -> Vec<u8> {
    let mut x = message(0x10, 0, 1, &[]);

    x.splice(..4, 8_u32.to_ne_bytes());

    capture(&[(SENT, x)])
}

#[test]
fn a_message_of_a_low_type_shows_its_type_and_payload() {
    assert_snapshot!(text(&a_low_type()));
}

#[test]
fn a_generic_header_with_a_reserved_byte_stays_raw() {
    assert_snapshot!(text(&a_generic_header_with_a_reserved_byte()));
}

#[test]
fn a_generic_header_cut_short_stays_raw() {
    assert_snapshot!(text(&a_generic_header_cut_short()));
}

#[test]
fn a_message_with_padding_that_is_not_zero_stays_raw() {
    assert_snapshot!(text(&padding_that_is_not_zero()));
}

#[test]
fn an_error_shorter_than_its_code_stays_raw() {
    assert_snapshot!(text(&a_short_error()));
}

#[test]
fn a_done_shorter_than_its_status_stays_raw() {
    assert_snapshot!(text(&a_short_done()));
}

#[test]
fn an_error_shows_its_whole_request() {
    assert_snapshot!(text(&an_error_with_its_whole_request()));
}

#[test]
fn an_error_with_a_request_longer_than_the_message_stays_raw() {
    assert_snapshot!(text(&an_error_with_a_request_longer_than_the_message()));
}

#[test]
fn an_ack_whose_tlvs_start_past_its_end_stays_raw() {
    assert_snapshot!(text(&an_ack_whose_tlvs_start_past_its_end()));
}

#[test]
fn a_control_message_shorter_than_its_header_teaches_no_family() {
    assert_snapshot!(text(&a_control_message_shorter_than_its_header()));
}

#[test_case(a_low_type() ; "a low type")]
#[test_case(a_generic_header_with_a_reserved_byte() ; "a generic header with a reserved byte")]
#[test_case(a_generic_header_cut_short() ; "a generic header cut short")]
#[test_case(padding_that_is_not_zero() ; "padding that is not zero")]
#[test_case(a_short_error() ; "a short error")]
#[test_case(a_short_done() ; "a short done")]
#[test_case(an_error_with_its_whole_request() ; "an error with its whole request")]
#[test_case(an_error_with_a_request_longer_than_the_message() ; "an error with a request longer than the message")]
#[test_case(an_ack_whose_tlvs_start_past_its_end() ; "an ack whose tlvs start past its end")]
#[test_case(a_control_message_shorter_than_its_header() ; "a control message shorter than its header")]
fn a_rare_shape_turns_back_into_its_bytes(x: Vec<u8>) {
    assert_eq!(to_capture(&text(&x), &specs()).unwrap(), x);
}

#[test]
fn a_control_spec_from_the_caller_gives_the_same_text() {
    let x = family_and_policy();

    let specs = [specs(), vec![NLCTRL.parse::<Spec>().unwrap()]].concat();

    assert_eq!(to_text(&x, &specs).unwrap(), text(&x));
}

#[test]
fn a_capture_with_an_unknown_direction_is_an_error() {
    assert_snapshot!(to_text(b"NLCP\x01\x07\0\0\0\0", &specs()).unwrap_err(), @"capture entry at byte 5: direction 7 is not known");
}
