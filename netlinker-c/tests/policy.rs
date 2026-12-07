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

    let source = Source::parse("tiny.yaml", text).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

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

    let source = Source::parse("tiny.yaml", text).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}

#[test]
fn the_policy_header_of_the_sample() {
    let source = Source::parse("specs/sample.yaml", include_str!("sample.yaml")).unwrap();

    let x = configure().generate(&source, Output::Policy).unwrap();

    assert_snapshot!(x);
}

fn span(x: Output) -> String {
    let source = Source::parse("specs/span.yaml", include_str!("span.yaml")).expect("a valid spec");

    configure().generate(&source, x).expect("a header")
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
