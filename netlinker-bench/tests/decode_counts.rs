#[path = "../benches/decode/counts.rs"]
mod counts;

use counts::{Id, Row, count, gate};
use hotpath::json::JsonReport;
use insta::assert_snapshot;

fn committed() -> Vec<Row> {
    serde_json::from_str(include_str!("../benches/decode/counts.json"))
        .expect("the committed counts")
}

#[test]
fn each_row_has_the_name_of_today() {
    let names: Vec<String> = Id::ALL.map(|x| Row::new(x, 0).name).into();

    assert_snapshot!(names.join("\n"), @"
    decode/stat/alloc_count
    decode/get/alloc_count
    encode/set/alloc_count
    ");
}

#[test]
fn the_committed_counts_are_the_counts_that_the_bench_holds() {
    assert_eq!(gate(&committed()), []);
}

#[test]
fn a_reply_without_a_list_and_a_request_allocate_nothing() {
    let zero: Vec<_> = committed()
        .into_iter()
        .filter(|x| x.value == 0)
        .map(|x| x.name)
        .collect();

    assert_eq!(zero, ["decode/stat/alloc_count", "encode/set/alloc_count"]);
}

fn report() -> JsonReport {
    serde_json::from_str(include_str!("decode_counts/report.json")).expect("the committed report")
}

#[test]
fn the_count_of_an_id_is_the_total_of_its_routine() {
    assert_eq!(count(&report(), Id::DecodeGet).unwrap(), 30);
}

#[test]
fn a_report_without_the_routine_is_an_error() {
    assert_eq!(
        count(&report(), Id::DecodeStat).map_err(|e| e.to_string()),
        Err("the allocation section has no row netlinker_bench::routine::decode_stat".to_owned())
    );
}

#[test]
fn a_report_with_another_number_of_calls_is_an_error() {
    let mut x = report();

    for row in x.functions_alloc.iter_mut().flat_map(|x| &mut x.data) {
        row.calls = 9;
    }

    assert_eq!(
        count(&x, Id::DecodeGet).map_err(|e| e.to_string()),
        Err("netlinker_bench::routine::decode_get: 9 calls, not 10".to_owned())
    );
}

#[test]
fn a_total_that_is_not_a_count_is_an_error() {
    let mut x = report();

    for row in x.functions_alloc.iter_mut().flat_map(|x| &mut x.data) {
        row.total = "30 B".to_owned();
    }

    assert_eq!(
        count(&x, Id::DecodeGet).map_err(|e| e.to_string()),
        Err("netlinker_bench::routine::decode_get: the total 30 B is not a count".to_owned())
    );
}

#[test]
fn a_report_without_counts_is_an_error() {
    let x = JsonReport {
        functions_alloc: None,
        ..report()
    };

    assert_eq!(
        count(&x, Id::DecodeGet).map_err(|e| e.to_string()),
        Err("the report has no allocation section".to_owned())
    );
}

#[test]
fn an_unknown_id_is_an_error() {
    assert_eq!(
        "decode/put".parse::<Id>().map_err(|e| e.to_string()),
        Err("decode/put is not a decode bench id".to_owned())
    );
}
