use crate::{
    ROOM, begin,
    driver::{assembly, drive, valuer},
    dump, encode, push, run, shown,
};
use netlinker_fixtures::stock::{Counter, Counters};
use test_case::test_case;

pub(crate) const COUNTERS: u8 = 14;

fn values(case: &str, room: usize) -> String {
    drive(valuer(), case, room, false)
}

pub(crate) fn counters(limit: bool, n: usize) -> Vec<u8> {
    let all: [(&str, u8, u64, u32, &[u8]); 3] = [
        ("rx", 1, 10, 100, &[0xaa]),
        ("tx", 2, 1 << 40, 200, &[0xbb, 0xcc]),
        ("drop", 3, 0, 300, &[]),
    ];

    let counter = all
        .into_iter()
        .take(n)
        .map(|(name, unit, count, x, mark)| Counter {
            name,
            unit,
            count,
            limit: limit.then_some(x),
            mark,
        })
        .collect();

    encode(&Counters { counter })
}

#[test_case("counters" ; "items with an optional attribute present")]
#[test_case("counters:absent" ; "items with an optional attribute absent")]
#[test_case("counters:empty" ; "no item")]
fn a_values_list_has_the_bytes_of_the_pulled_list(case: &str) {
    assert_eq!(values(case, ROOM), run(case, ROOM, false));
}

#[test_case("counters" ; "items with an optional attribute present")]
#[test_case("counters:absent" ; "items with an optional attribute absent")]
#[test_case("counters:empty" ; "no item")]
fn a_values_list_has_the_bytes_of_the_pushed_list(case: &str) {
    assert_eq!(values(case, ROOM), push(case, ROOM));
}

#[test_case("counters", counters(true, 3) ; "items with an optional attribute present")]
#[test_case("counters:absent", counters(false, 3) ; "items with an optional attribute absent")]
#[test_case("counters:empty", vec![] ; "no item")]
fn a_values_list_has_the_bytes_of_the_rust_encoder(case: &str, body: Vec<u8>) {
    assert_eq!(values(case, ROOM), shown("0", &dump(COUNTERS, &body)));
}

#[test_case(0 ; "the first item")]
#[test_case(2 ; "the last item")]
fn a_values_item_that_does_not_fit_is_emsgsize_and_leaves_the_message_out(before: usize) {
    let room = begin().len() + 20 + counters(true, before).len() + 7;

    assert_eq!(values("counters", room), shown("EMSGSIZE", &begin()));
}

#[test]
fn a_values_item_that_does_not_fit_leaves_the_buffer_as_it_was_before_that_item() {
    let room = begin().len() + counters(true, 2).len() + 7;

    assert_eq!(
        values("items", room),
        shown("EMSGSIZE", &[begin(), counters(true, 2)].concat())
    );
}

#[test]
fn the_error_of_each_is_returned_by_a_values_list_and_leaves_the_message_out() {
    assert_eq!(values("counters:fail", ROOM), shown("EIO", &begin()));
}

#[test]
fn a_null_required_string_of_a_values_item_is_einval_and_leaves_the_message_out() {
    assert_eq!(values("counters:null", ROOM), shown("EINVAL", &begin()));
}

#[test]
fn a_null_required_string_of_a_values_item_leaves_no_part_of_the_item() {
    assert_eq!(
        values("items:null", ROOM),
        shown("EINVAL", &[begin(), counters(true, 1)].concat())
    );
}

fn indirect(line: &str) -> bool {
    let mut words = line.split_whitespace();

    match (words.next(), words.next()) {
        (Some(op), Some(target)) => {
            op == "br"
                || op.starts_with("blr")
                || op.starts_with("braa")
                || op.starts_with("brab")
                || ((op.starts_with("call") || op.starts_with("jmp")) && target.starts_with('*'))
        }
        _ => false,
    }
}

fn named(line: &str) -> bool {
    ["put_values", "nest_values", "_each"]
        .iter()
        .any(|x| line.contains(x))
}

#[test]
fn the_values_path_at_o2_has_no_call_of_a_put_or_a_nest_and_no_indirect_call() {
    let found: Vec<String> = assembly("inline")
        .lines()
        .filter(|x| indirect(x) || named(x))
        .map(str::to_owned)
        .collect();

    assert_eq!(found, Vec::<String>::new());
}
