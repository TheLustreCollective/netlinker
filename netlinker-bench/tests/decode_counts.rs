use hotpath::json::JsonReport;
use insta::assert_snapshot;
use netlinker_bench::{
    counts::{Bmf, Id, Unit, allocations, bmf, count, gate},
    routine, session, set,
};

fn committed() -> Bmf {
    serde_json::from_str(include_str!("../benches/decode/counts.json"))
        .expect("the committed counts")
}

#[test]
fn the_counts_are_in_the_bencher_metric_format() {
    let x = bmf(Unit::Instructions, [(Id::DecodeGet, 1234)]);

    assert_snapshot!(serde_json::to_string_pretty(&x).unwrap(), @r#"
    {
      "decode/get": [
        {
          "measures": {
            "instructions": {
              "value": 1234
            }
          }
        }
      ]
    }
    "#);
}

#[test]
fn the_committed_counts_are_the_counts_that_the_bench_holds() {
    assert_eq!(gate(&committed()), []);
}

#[test]
fn the_gate_names_each_id_without_its_allocation_count() {
    let x = bmf(Unit::Instructions, Id::ALL.map(|id| (id, 1)));

    assert_eq!(gate(&x), Id::ALL);
}

#[test]
fn a_reply_without_a_list_and_a_request_allocate_nothing() {
    let x = committed();

    let zero: Vec<_> = Id::ALL
        .into_iter()
        .filter(|&id| allocations(&x, id) == Some(0))
        .collect();

    assert_eq!(zero, [Id::DecodeStat, Id::EncodeSet]);
}

#[test]
fn a_replay_allocates_the_same_for_ten_and_a_thousand_requests() {
    let x = committed();

    assert_eq!(
        allocations(&x, Id::ReplayTen),
        allocations(&x, Id::ReplayThousand)
    );
}

#[test]
fn a_replay_of_a_session_answers_each_request() {
    assert_eq!(
        session(1000).and_then(|x| routine::replay((x, &set(), 1000))),
        Ok(())
    );
}

fn report() -> JsonReport {
    serde_json::from_str(include_str!("decode_counts/report.json")).expect("the committed report")
}

#[test]
fn the_count_of_an_id_is_the_total_of_its_routine() {
    assert_eq!(
        count(&report(), Unit::Allocations, Id::DecodeGet).unwrap(),
        30
    );
}

#[test]
fn a_report_without_the_routine_is_an_error() {
    assert_eq!(
        count(&report(), Unit::Allocations, Id::DecodeStat).map_err(|e| e.to_string()),
        Err("the allocations section has no row netlinker_bench::routine::decode_stat".to_owned())
    );
}

#[test]
fn a_report_with_another_number_of_calls_is_an_error() {
    let mut x = report();

    for row in x.functions_alloc.iter_mut().flat_map(|x| &mut x.data) {
        row.calls = 9;
    }

    assert_eq!(
        count(&x, Unit::Allocations, Id::DecodeGet).map_err(|e| e.to_string()),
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
        count(&x, Unit::Allocations, Id::DecodeGet).map_err(|e| e.to_string()),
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
        count(&x, Unit::Allocations, Id::DecodeGet).map_err(|e| e.to_string()),
        Err("the report has no allocations section".to_owned())
    );
}

#[test]
fn a_report_without_instruction_counts_is_an_error() {
    assert_eq!(
        count(&report(), Unit::Instructions, Id::DecodeGet).map_err(|e| e.to_string()),
        Err("the report has no instructions section".to_owned())
    );
}

#[test]
fn an_unknown_id_is_an_error() {
    assert_eq!(
        "decode/put".parse::<Id>().map_err(|e| e.to_string()),
        Err("decode/put is not a decode bench id".to_owned())
    );
}
