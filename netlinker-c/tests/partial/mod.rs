use crate::{
    MULTI, ROOM, begin,
    driver::{drive, partial},
    message, shown,
    values::{COUNTERS, counters},
};
use test_case::test_case;

const ITEMS: usize = 3;
const HEADER: usize = 20;

fn run(case: &str, room: usize) -> String {
    drive(partial(), case, room, false)
}

fn split(before: &[u8], each: usize) -> String {
    let all = counters(true, ITEMS);
    let at = |n: usize| counters(true, n.min(ITEMS)).len();

    (0..ITEMS)
        .step_by(each)
        .map(|from| {
            let to = (from + each).min(ITEMS);

            let result = match to < ITEMS {
                true => "1",
                false => "0",
            };

            let items = all.get(at(from)..at(to)).expect("a run of items");

            let before = match from {
                0 => before,
                _ => &[],
            };

            shown(result, &[before, &message(MULTI, COUNTERS, items)].concat())
        })
        .collect()
}

#[test]
fn a_partial_list_that_fits_is_one_message() {
    assert_eq!(run("split", ROOM), split(&[], ITEMS));
}

#[test_case(1 ; "one item in each message")]
#[test_case(2 ; "two items in the first message")]
fn a_partial_list_that_does_not_fit_gives_each_item_one_time_in_order(each: usize) {
    let room = HEADER + counters(true, each).len() + 7;

    assert_eq!(run("split", room), split(&[], each));
}

#[test]
fn a_partial_list_after_a_message_in_the_buffer_keeps_that_message_and_gives_each_item_one_time_in_order()
 {
    let room = begin().len() + HEADER + counters(true, 1).len() + 7;

    assert_eq!(run("split:behind", room), split(&begin(), 1));
}

#[test]
fn a_partial_list_after_a_message_in_the_buffer_whose_first_item_does_not_fit_is_emsgsize_and_leaves_the_buffer_as_it_was()
 {
    assert_eq!(
        run("counters", begin().len() + HEADER + 7),
        shown("EMSGSIZE", &begin())
    );
}

#[test]
fn a_partial_list_whose_first_item_does_not_fit_is_emsgsize_and_leaves_the_buffer_empty() {
    assert_eq!(run("split", HEADER + 7), shown("EMSGSIZE", &[]));
}

#[test]
fn the_error_of_a_step_in_a_partial_list_is_returned_and_leaves_the_buffer_empty() {
    assert_eq!(run("split:fail", ROOM), shown("EIO", &[]));
}
