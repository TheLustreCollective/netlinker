use crate::{
    spec::Spec,
    text::{
        tests::{GADGET, error, specs},
        to_capture,
    },
};
use insta::assert_snapshot;
use test_case::test_case;

fn whole(text: &str) -> String {
    to_capture(text, &specs()).unwrap_err().to_string()
}

#[test_case("- netlinker-capture: 1", "the text does not start with `netlinker-capture: 1`" ; "a document that is a list")]
#[test_case("netlinker-capture: 1\nfamilies: [ gadget ]", "`families`: expected a mapping" ; "families that are a list")]
#[test_case("netlinker-capture: 1\nfamilies: { 5: 26 }", "`families`: expected a string" ; "a family name that is a number")]
#[test_case("netlinker-capture: 1\nfamilies: { gadget: x }", "`families.gadget`: expected an integer" ; "a family id that is a name")]
#[test_case("netlinker-capture: 1\nfamilies: { gadget: 70000 }", "`families.gadget`: 70000 is out of range for a family id" ; "a family id too large")]
#[test_case("netlinker-capture: 1\nport: ~", "`port`: expected an integer" ; "a port that is null")]
#[test_case("netlinker-capture: 1\nport: -1", "`port`: -1 is out of range for u32" ; "a negative port")]
#[test_case("netlinker-capture: 1\nentries: 5", "`entries`: expected a list" ; "entries that are no list")]
#[test_case("netlinker-capture: 1\nentries: [ 5 ]", "entry 1, ``: expected a mapping" ; "an entry that is no mapping")]
#[test_case("netlinker-capture: 1\nentries: [ { sent: [], received: [] } ]", "entry 1, ``: expected a mapping with one key" ; "an entry with two directions")]
#[test_case("netlinker-capture: 1\nentries: [ { sent: 5 } ]", "entry 1, `sent`: expected a list" ; "messages that are no list")]
#[test_case("netlinker-capture: 1\nentries: [ { ~: [] } ]", "entry 1, ``: unknown key ~" ; "a direction that is null")]
#[test_case("netlinker-capture: 1\ntail: xyz", "`tail`: `xyz` is not bytes in hex" ; "a tail that is no hex")]
#[test_case("netlinker-capture: 1\ncolor: red", "``: unknown key color" ; "an unknown key at the top")]
fn a_wrong_document_is_an_error_at_its_place(text: &str, outcome: &str) {
    assert_eq!(whole(text), outcome);
}

#[test]
fn a_number_that_is_no_integer_is_a_parse_error() {
    assert_snapshot!(whole("netlinker-capture: 1\nport: 1.5"));
}

#[test]
fn an_integer_past_64_bits_is_a_parse_error() {
    assert_snapshot!(whole("netlinker-capture: 1\nport: 18446744073709551616"));
}

const ALIASES: &str = "a: &a [x, x, x, x, x, x, x, x, x, x]
b: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a, *a]
c: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b, *b]
d: &d [*c, *c, *c, *c, *c, *c, *c, *c, *c, *c]
e: &e [*d, *d, *d, *d, *d, *d, *d, *d, *d, *d]
f: &f [*e, *e, *e, *e, *e, *e, *e, *e, *e, *e]
";

#[test]
fn a_small_text_that_aliases_multiply_past_the_node_limit_is_a_parse_error() {
    assert_snapshot!(error(ALIASES).lines().next().unwrap(), @"error: line 9 column 12: budget breached: Nodes { nodes: 250001 }");
}

#[test]
fn a_key_that_is_a_mapping_shows_in_block_form() {
    assert_snapshot!(whole(
        "netlinker-capture: 1\nentries:\n  - ? { a: [ [ { b: 1 } ] ] }\n    : []"
    ));
}

const SENT: &str = "entries:\n  - sent:\n      - ";

#[test_case("{ seq: 1 }", "entry 1, message 1, ``: no key `one of family, error, done and type`" ; "a message of no form")]
#[test_case("{ family: gadget, error: 0, seq: 1 }", "entry 1, message 1, ``: no key `one of family, error, done and type`" ; "a message of two forms")]
#[test_case("{ family: 70000, seq: 1 }", "entry 1, message 1, `family`: 70000 is out of range for a family id" ; "a family id too large")]
#[test_case("{ error: x, seq: 1 }", "entry 1, message 1, `error`: expected an integer" ; "an error code that is a name")]
#[test_case("{ done: x, seq: 1 }", "entry 1, message 1, `done`: expected an integer" ; "a status that is a name")]
#[test_case("{ type: x, seq: 1 }", "entry 1, message 1, `type`: expected an integer" ; "a type that is a name")]
#[test_case("{ type: 5, seq: -1 }", "entry 1, message 1, `seq`: -1 is out of range for u32" ; "a negative seq")]
#[test_case("{ type: 5, seq: 1, port: x }", "entry 1, message 1, `port`: expected an integer" ; "a port that is a name")]
#[test_case("{ type: 5, seq: 1, payload: zz }", "entry 1, message 1, `payload`: `zz` is not bytes in hex" ; "a payload that is no hex")]
#[test_case("{ type: 5, seq: 1, flags: 5 }", "entry 1, message 1, `flags`: expected a list" ; "flags that are no list")]
#[test_case("{ type: 5, seq: 1, flags: [ 70000 ] }", "entry 1, message 1, `flags`: 70000 is out of range for a flag" ; "a flag too large")]
#[test_case("{ done: 0, seq: 1, payload: \"00\" }", "entry 1, message 1, ``: unknown key payload" ; "a status with a payload")]
#[test_case("{ family: gadget, seq: 1 }", "entry 1, message 1, ``: no key `command`" ; "a message with no command")]
#[test_case("{ family: gadget, command: 300, seq: 1 }", "entry 1, message 1, `command`: 300 is out of range for u8" ; "a command too large")]
#[test_case("{ family: gadget, command: get, seq: 1, version: 300 }", "entry 1, message 1, `version`: 300 is out of range for u8" ; "a version too large")]
#[test_case("{ family: gadget, command: get, seq: 1, header: {} }", "entry 1, message 1, ``: unknown key header" ; "a header that the family does not have")]
#[test_case("[ 1 ]", "entry 1, message 1, ``: expected a mapping" ; "a message that is a list")]
#[test_case("{ error: 0, seq: 1 }", "entry 1, message 1, ``: no key `request`" ; "an error with no request")]
#[test_case("{ type: 5, seq: 1, payload: 5 }", "entry 1, message 1, `payload`: expected a string" ; "a payload that is a number")]
#[test_case("{ error: 0, seq: 1, request: zz }", "entry 1, message 1, `request`: `zz` is not bytes in hex" ; "a raw request that is no hex")]
#[test_case("{ error: 0, seq: 1, request: { length: x } }", "entry 1, message 1, `request.length`: expected an integer" ; "a request length that is a name")]
#[test_case("{ error: 0, seq: 1, request: { length: 20, seq: 1 } }", "entry 1, message 1, `request`: no key `one of family, error, done and type`" ; "a capped request of no form")]
#[test_case("{ error: 0, seq: 1, request: { length: 20, type: 5, flags: 5, seq: 1 } }", "entry 1, message 1, `request.flags`: expected a list" ; "a capped request with flags that are no list")]
#[test_case("{ error: 0, seq: 1, request: { length: 20, type: 5 } }", "entry 1, message 1, `request`: no key `seq`" ; "a capped request with no seq")]
#[test_case("{ error: 0, seq: 1, request: { length: 20, type: 5, seq: x } }", "entry 1, message 1, `request.seq`: expected an integer" ; "a capped request with a seq that is a name")]
#[test_case("{ error: 0, seq: 1, request: { length: 20, type: 5, seq: 1, port: x } }", "entry 1, message 1, `request.port`: expected an integer" ; "a capped request with a port that is a name")]
#[test_case("{ error: 0, seq: 1, request: { length: 20, type: 5, seq: 1, color: red } }", "entry 1, message 1, `request`: unknown key color" ; "a capped request with an unknown key")]
#[test_case("{ done: 0, seq: 1, ext-ack: 5 }", "entry 1, message 1, `ext-ack`: expected a list" ; "an extended ack that is no list")]
#[test_case("{ done: 0, seq: 1, ext-ack: [ { color: 1 } ] }", "entry 1, message 1, `ext-ack.color`: attribute set `extended ack` has no attribute `color`" ; "an unknown extended ack attribute")]
#[test_case("{ done: 0, seq: 1, ext-ack: [ { 5: 1 } ] }", "entry 1, message 1, `ext-ack.5`: expected a string" ; "an extended ack name that is a number")]
fn a_wrong_message_is_an_error_at_its_place(message: &str, outcome: &str) {
    assert_eq!(error(&format!("{SENT}{message}")), outcome);
}

#[test]
fn an_error_takes_its_request_raw() {
    let text = "netlinker-capture: 1\nentries:\n  - received:\n      - { error: 0, seq: 1, request: \"0102\" }";

    assert!(to_capture(text, &specs()).is_ok());
}

#[test]
fn a_spec_that_does_not_resolve_is_an_error_of_the_text_too() {
    let spec: Spec = GADGET.replace("enum: mode", "enum: moods").parse().unwrap();

    assert_snapshot!(to_capture("netlinker-capture: 1\n", &[spec]).unwrap_err(), @"spec of family `gadget`: attribute `device.mode`: no definition `moods`");
}

#[test]
fn attributes_of_a_family_with_no_spec_are_an_error() {
    assert_snapshot!(whole("netlinker-capture: 1\nfamilies: { other: 40 }\nentries:\n  - sent:\n      - { family: other, command: 1, seq: 1, attributes: [ { speed: 1 } ] }"), @"entry 1, message 1, `attributes.speed`: no spec of family `other` gives the name `speed`");
}
