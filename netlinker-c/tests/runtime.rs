use insta::assert_snapshot;
use netlinker_c::configure;

#[test]
fn the_runtime_header() {
    assert_snapshot!(configure().runtime().unwrap());
}

#[test]
fn the_runtime_header_takes_the_licence_of_the_builder() {
    let x = configure().licence("GPL-2.0 OR MIT").runtime().unwrap();

    assert_eq!(
        x.lines().next(),
        Some("/* SPDX-License-Identifier: GPL-2.0 OR MIT */")
    );
}

#[test]
fn a_licence_that_closes_the_comment_is_refused() {
    let x = configure().licence("MIT */ int x; /*").runtime();

    assert_eq!(
        x.map_err(|e| e.to_string()),
        Err("the SPDX line of the spec is `MIT */ int x; /*`, but an SPDX expression has only letters, digits, spaces and `. - + : ( )`".to_owned())
    );
}
