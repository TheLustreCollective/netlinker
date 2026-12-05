use netlinker_bench::{
    replay::{routine, session},
    set,
};

#[test]
fn a_replay_of_a_session_answers_each_request() {
    assert_eq!(
        session(1000).and_then(|x| routine((x, &set(), 1000))),
        Ok(())
    );
}
