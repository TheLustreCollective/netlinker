mod spec;

use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};
use test_case::test_case;

#[test]
fn a_subset_of_a_subset_has_the_names_of_the_first_set() {
    let text = "
name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
  - { name: inner, subset-of: tiny, attributes: [ { name: id } ] }
  - { name: outer, subset-of: inner, attributes: [ { name: id } ] }
operations:
  list:
    - { name: get, doc: Get., attribute-set: outer, do: { request: { attributes: [ id ] } } }
";

    let x = spec::generate(&configure(), "tiny.yaml", text, Output::Policy).unwrap();

    assert_snapshot!(x);
}

#[test]
fn a_spec_that_the_uapi_header_refuses_gives_a_policy_header() {
    let text = "
name: tiny
doc: A tiny family.
definitions:
  - { name: perm, type: flags, entries: [ read ], render-max: true }
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }
";

    let x = spec::generate(&configure(), "tiny.yaml", text, Output::Policy).unwrap();

    assert_snapshot!(x);
}

#[test]
fn the_policy_header_of_the_sample() {
    let source = Source::parse("specs/sample.yaml", include_str!("sample.yaml")).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}

fn intake(x: Output) -> String {
    spec::generate(
        &configure(),
        "tests/intake/intake.yaml",
        include_str!("intake/intake.yaml"),
        x,
    )
    .expect("a header")
}

#[test]
fn the_policy_header_with_a_reader_for_each_attribute_type() {
    assert_snapshot!(intake(Output::Policy));
}

#[test]
fn the_family_header_with_a_reader_for_each_attribute_type() {
    assert_snapshot!(intake(Output::Family));
}

fn span(x: Output) -> String {
    spec::generate(
        &configure(),
        "specs/span.yaml",
        include_str!("span.yaml"),
        x,
    )
    .expect("a header")
}

#[test]
fn the_policy_header_with_each_range_form() {
    assert_snapshot!(span(Output::Policy));
}

#[test]
fn the_family_header_with_range_records() {
    assert_snapshot!(span(Output::Family));
}

#[test_case("big", "netlink_range_validation", "0", "100000ULL" ; "an unsigned max above the short fields")]
#[test_case("low", "netlink_range_validation_signed", "-100000LL", "S32_MAX" ; "a signed min below the short fields")]
#[test_case("both", "netlink_range_validation_signed", "-5LL", "5000000000LL" ; "both bounds with one of them large")]
#[test_case("floor", "netlink_range_validation", "100000ULL", "U32_MAX" ; "only a large min")]
#[test_case("ceiling", "netlink_range_validation_signed", "S32_MIN", "40000LL" ; "only a large max on a signed type")]
#[test_case("wide", "netlink_range_validation", "0", "U32_MAX" ; "a named limit that takes the pointer form")]
#[test_case("huge", "netlink_range_validation", "0", "U64_MAX" ; "the largest u64")]
#[test_case("shadow", "netlink_range_validation_signed", "S32_MIN", "SPAN_S16_MAX" ; "a constant with the name of a limit")]
#[test_case("deep", "netlink_range_validation_signed", "S64_MIN", "-40000LL" ; "the smallest s64")]
#[test_case("port", "netlink_range_validation", "40000ULL", "U16_MAX" ; "a big-endian type")]
#[test_case("half", "netlink_range_validation", "0", "3000000000ULL" ; "an unsigned max above the largest s32")]
fn a_bound_outside_the_short_fields_gets_a_record(
    attribute: &str,
    kind: &str,
    min: &str,
    max: &str,
) {
    let record = format!(
        "static const struct {kind} span_a_{attribute}_range = {{\n\t.min = {min},\n\t.max = {max},\n}};"
    );

    assert!(span(Output::Policy).contains(&record), "{record}");
}

#[test_case("\t[SPAN_A_BYTE] = NLA_POLICY_MAX(NLA_U8, U8_MAX)," ; "a named limit that fits the short fields")]
#[test_case("\t[SPAN_A_BIG] = NLA_POLICY_FULL_RANGE(NLA_U32, &span_a_big_range)," ; "an unsigned type")]
#[test_case("\t[SPAN_A_LOW] = NLA_POLICY_FULL_RANGE_SIGNED(NLA_S32, &span_a_low_range)," ; "a signed type")]
fn the_policy_entry_of_a_bound(line: &str) {
    assert!(span(Output::Policy).lines().any(|x| x == line));
}

#[test]
fn an_attribute_in_two_request_policies_gets_one_record() {
    assert_eq!(
        span(Output::Policy)
            .matches(" span_a_big_range = {")
            .count(),
        1
    );
}

#[test_case("!netlinker_uwithin(x->floor, 100000ULL, UINT32_MAX)" ; "an unsigned limit")]
#[test_case("!netlinker_within(x->deep, INT64_MIN, -40000LL)" ; "a signed limit")]
fn the_user_header_writes_a_limit_with_the_names_of_stdint(check: &str) {
    assert!(span(Output::User).contains(check));
}

const PICK: &str = "# SPDX-License-Identifier: MIT
name: pick
doc: A family whose integer attributes name a definition.
definitions:
  - { name: mode, type: enum, entries: [ idle, busy, gone ] }
  - { name: level, type: enum, value-start: 2, entries: [ low, high ] }
  - { name: perm, type: flags, entries: [ read, write ] }
  - { name: wide, type: enum, value-start: 40000, entries: [ first, last ] }
  - { name: sparse, type: enum, entries: [ a, { name: b, value: 5 } ] }
attribute-sets:
  - name: pick
    attributes:
      - { name: mode, type: u8, enum: mode }
      - { name: level, type: u8, enum: level }
      - { name: offset, type: s32, enum: mode }
      - { name: capped, type: u8, enum: level, checks: { max: 2 } }
      - { name: perm, type: u32, enum: perm }
      - { name: bits, type: u32, enum: mode, enum-as-flags: true }
      - { name: wide, type: u32, enum: wide }
      - { name: sparse, type: u8, enum: sparse }
      - { name: inner, type: nest, nested-attributes: inner }
  - name: inner
    attributes:
      - { name: mode, type: u8, enum: mode }
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: pick
      do:
        request:
          attributes: [ mode, level, offset, capped, perm, bits, wide, inner ]
        reply:
          attributes: [ sparse ]
";

#[test_case("\t[PICK_A_MODE] = NLA_POLICY_MAX(NLA_U8, PICK_MODE_GONE)," ; "an enum from 0 gives its max")]
#[test_case("\t[PICK_A_LEVEL] = NLA_POLICY_RANGE(NLA_U8, PICK_LEVEL_LOW, PICK_LEVEL_HIGH)," ; "an enum that starts above 0 gives a range")]
#[test_case("\t[PICK_A_OFFSET] = NLA_POLICY_RANGE(NLA_S32, PICK_MODE_IDLE, PICK_MODE_GONE)," ; "a signed attribute gives a range from the lowest value")]
#[test_case("\t[PICK_A_CAPPED] = NLA_POLICY_RANGE(NLA_U8, PICK_LEVEL_LOW, 2)," ; "a max of the spec below the highest entry wins and the min comes from the enum")]
#[test_case("\t[PICK_A_PERM] = NLA_POLICY_MASK(NLA_U32, 0x3)," ; "a flags definition gives its mask")]
#[test_case("\t[PICK_A_BITS] = NLA_POLICY_MASK(NLA_U32, 0x7)," ; "an enum as flags gives the mask of its bits")]
#[test_case("\t[PICK_A_WIDE] = NLA_POLICY_FULL_RANGE(NLA_U32, &pick_a_wide_range)," ; "an enum above the short fields gives a record")]
fn the_policy_entry_of_an_attribute_that_names_a_definition(line: &str) {
    assert!(
        spec::generate(&configure(), "pick.yaml", PICK, Output::Policy)
            .is_ok_and(|x| x.lines().any(|x| x == line)),
        "{line}"
    );
}

#[test]
fn the_record_of_an_enum_above_the_short_fields_has_the_names_of_its_entries() {
    assert!(spec::generate(&configure(), "pick.yaml", PICK, Output::Policy).is_ok_and(|x| x.contains(
        "static const struct netlink_range_validation pick_a_wide_range = {\n\t.min = PICK_WIDE_FIRST,\n\t.max = PICK_WIDE_LAST,\n};"
    )));
}

#[test_case(Output::Policy ; "the policy header")]
#[test_case(Output::Family ; "the family header")]
fn the_nested_policy_has_the_rule_of_an_enum(x: Output) {
    assert!(
        spec::generate(&configure(), "pick.yaml", PICK, x).is_ok_and(|x| {
            x.lines()
                .any(|x| x == "\t[PICK_A_INNER_MODE] = NLA_POLICY_MAX(NLA_U8, PICK_MODE_GONE),")
        })
    );
}

#[test]
fn an_enum_with_a_gap_on_a_request_attribute_is_an_error() {
    assert_eq!(
        spec::generate(
            &configure(),
            "pick.yaml",
            &PICK.replace("attributes: [ mode, level", "attributes: [ sparse, mode, level"),
            Output::Policy
        )
        .map_err(|x| x.to_string()),
        Err("attribute `pick.sparse`: the enum `sparse` has a gap between its values, so its range does not make a policy; give the request attribute `checks` with `min` or `max`".to_owned())
    );
}

#[test]
fn an_enum_with_a_gap_on_a_reply_attribute_gives_a_user_header() {
    assert!(spec::generate(&configure(), "pick.yaml", PICK, Output::User).is_ok());
}
