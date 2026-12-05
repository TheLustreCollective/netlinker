use insta::assert_snapshot;
use netlinker_c::{Builder, Output, Source, configure};

fn generate(builder: &Builder) -> String {
    let source =
        Source::parse("specs/relay.yaml", include_str!("kernel.yaml")).expect("a valid spec");

    builder
        .generate(&source, Output::Family)
        .expect("a family header")
}

#[test]
fn the_family_header_of_the_sample() {
    assert_snapshot!(generate(&configure()));
}

#[test]
fn the_family_header_with_both_guards() {
    let x = generate(
        &configure()
            .validate_guard("HAVE_GENL_VALIDATE")
            .resv_start_op_guard("HAVE_GENL_RESV_START_OP"),
    );

    assert_snapshot!(x);
}

#[test]
fn the_family_header_with_parallel_ops() {
    assert_snapshot!(generate(&configure().parallel_ops(true)));
}

#[test]
fn the_family_header_with_netnsok() {
    assert_snapshot!(generate(&configure().netnsok(true)));
}
