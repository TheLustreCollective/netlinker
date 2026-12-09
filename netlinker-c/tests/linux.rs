use insta::assert_snapshot;
use netlinker_c::{Output, Source, configure};
use netlinker_fixtures::scratch;
use std::{fs, process::Command};
use test_case::test_case;

const GET: u8 = 1;
const BEGIN: u8 = 2;
const PUT: u8 = 2;
const INNER: u16 = 8;
const INNERS: u16 = 10;

fn libnl() -> Vec<String> {
    let x = Command::new("pkg-config")
        .args(["--cflags", "--libs", "libnl-genl-3.0"])
        .output()
        .expect("pkg-config runs");

    String::from_utf8(x.stdout)
        .expect("pkg-config writes text")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn headers(family: &str, spec: &str) -> [(String, String); 2] {
    let source = Source::parse(format!("specs/{family}.yaml"), spec).expect("a valid spec");
    let header = |x| configure().generate(&source, x).expect("a header");

    [
        (format!("linux/{family}.h"), header(Output::Uapi)),
        (format!("{family}.h"), header(Output::User)),
    ]
}

fn run(name: &str, families: &[(&str, &str)], files: &[(&str, String)], args: &[&str]) -> String {
    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), &format!("linux-{name}"));

    let runtime = (
        "netlinker.h".to_owned(),
        configure().runtime().expect("a runtime header"),
    );

    for (name, text) in [runtime]
        .into_iter()
        .chain(
            families
                .iter()
                .flat_map(|(family, spec)| headers(family, spec)),
        )
        .chain(
            files
                .iter()
                .map(|(name, text)| ((*name).to_owned(), text.clone())),
        )
    {
        let path = dir.join(name);

        fs::create_dir_all(path.parent().expect("a file in the scratch directory"))
            .expect("a scratch directory");
        fs::write(path, text).expect("a scratch file");
    }

    let program = dir.join("driver");

    let build = Command::new("cc")
        .args(["-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror"])
        .arg(format!("-I{}", dir.display()))
        .arg(dir.join("main.c"))
        .arg("-o")
        .arg(&program)
        .args(libnl())
        .output()
        .expect("the C compiler runs");

    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let x = Command::new(&program)
        .args(args)
        .output()
        .expect("the driver runs");

    assert!(x.status.success(), "{}", String::from_utf8_lossy(&x.stderr));

    String::from_utf8(x.stdout).expect("the driver writes text")
}

fn attribute(kind: u16, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(4 + payload.len()).expect("a short attribute");
    let mut x = [len.to_ne_bytes(), kind.to_ne_bytes()].concat();

    x.extend_from_slice(payload);
    x.resize(x.len().next_multiple_of(4), 0);
    x
}

fn nest(kind: u16, attributes: &[Vec<u8>]) -> Vec<u8> {
    attribute(kind | 0x8000, &attributes.concat())
}

fn header(flags: u16, sequence: u32, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(16 + body.len()).expect("a short message");

    [
        len.to_ne_bytes().as_slice(),
        &32_u16.to_ne_bytes(),
        &flags.to_ne_bytes(),
        &sequence.to_ne_bytes(),
        &0_u32.to_ne_bytes(),
        body,
    ]
    .concat()
}

fn message(body: &[u8]) -> Vec<u8> {
    header(0, 1, body)
}

fn command(command: u8, attributes: &[Vec<u8>]) -> Vec<u8> {
    message(&[vec![command, 1, 0, 0], attributes.concat()].concat())
}

fn reply(attributes: &[Vec<u8>]) -> Vec<u8> {
    command(GET, attributes)
}

fn item(id: u32) -> Vec<u8> {
    command(GET, &[attribute(1, &id.to_ne_bytes())])
}

fn begin() -> Vec<u8> {
    command(BEGIN, &[attribute(1, &7_u32.to_ne_bytes())])
}

fn cases() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "each scalar",
            reply(&[
                attribute(1, &[0; 4]),
                attribute(2, &[]),
                attribute(3, &[1]),
                attribute(4, &0x1234_u16.to_ne_bytes()),
                attribute(5, &7_u32.to_ne_bytes()),
                attribute(6, &(1_u64 << 40).to_ne_bytes()),
                attribute(7, &(-3_i8).to_ne_bytes()),
                attribute(8, &(-5_i16).to_ne_bytes()),
                attribute(9, &9_i32.to_ne_bytes()),
                attribute(10, &(-(1_i64 << 40)).to_ne_bytes()),
                attribute(11, &100_u32.to_ne_bytes()),
                attribute(12, &(-9_i64).to_ne_bytes()),
                attribute(13, &8080_u16.to_be_bytes()),
                attribute(14, &[192, 168, 1, 2]),
                attribute(15, b"eth0\0"),
                attribute(16, b"a label\0"),
                attribute(17, &[1, 2, 3]),
                attribute(18, &[]),
                attribute(19, &3_u32.to_ne_bytes()),
            ]),
        ),
        (
            "uint of 8 bytes and sint of 4 bytes",
            reply(&[
                attribute(11, &42_u64.to_ne_bytes()),
                attribute(12, &(-7_i32).to_ne_bytes()),
            ]),
        ),
        (
            "nests and cursors",
            reply(&[
                nest(
                    20,
                    &[
                        attribute(1, &1_u32.to_ne_bytes()),
                        attribute(2, &[1, 2, 3, 4, 5, 6]),
                        attribute(3, &[7, 8]),
                        attribute(4, &[9]),
                        nest(5, &[attribute(1, &9_u32.to_ne_bytes()), attribute(2, &[])]),
                    ],
                ),
                nest(21, &[attribute(1, &2_u32.to_ne_bytes())]),
                attribute(22, &7_u32.to_ne_bytes()),
                attribute(15, b"eth1\0"),
                attribute(22, &8_u32.to_ne_bytes()),
                nest(21, &[attribute(1, &3_u32.to_ne_bytes())]),
                attribute(22, &9_u32.to_ne_bytes()),
                nest(23, &[attribute(1, &[0; 4])]),
            ]),
        ),
        (
            "a bad key in a nest",
            reply(&[nest(20, &[attribute(2, &[1, 2, 3, 4, 5])])]),
        ),
        (
            "the last attribute wins",
            reply(&[attribute(15, b"first\0"), attribute(15, b"last\0")]),
        ),
        ("no attribute", reply(&[])),
        (
            "a wrong length",
            reply(&[attribute(4, &0_u32.to_ne_bytes())]),
        ),
        ("an unknown attribute", reply(&[attribute(99, &[])])),
        ("a string with no NUL", reply(&[attribute(15, b"eth0")])),
        (
            "a string with a NUL inside",
            reply(&[attribute(15, b"et\0h0\0")]),
        ),
        (
            "a string longer than its max-len",
            reply(&[attribute(15, b"a name of sixteen\0")]),
        ),
        (
            "a value below its min",
            reply(&[attribute(5, &0_u32.to_ne_bytes())]),
        ),
        (
            "a mask bit out of the flags",
            reply(&[attribute(19, &4_u32.to_ne_bytes())]),
        ),
        ("a flag with a value", reply(&[attribute(2, &[1, 0, 0, 0])])),
        (
            "a bad item of a multi-attr",
            reply(&[attribute(22, &[1, 0])]),
        ),
        (
            "an attribute past the end of the message",
            reply(&[
                [12_u16.to_ne_bytes(), 5_u16.to_ne_bytes()].concat(),
                vec![1, 0, 0, 0],
            ]),
        ),
        ("a short generic header", message(&[1, 1])),
    ]
}

fn gets() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("a reply reader gets an event message", begin()),
        (
            "a record, an event, a record",
            [item(1), begin(), item(2)].concat(),
        ),
        (
            "a short generic header with the command of an event",
            message(&[BEGIN, 1]),
        ),
        ("the body of an event with the command of a record", item(7)),
    ]
}

fn scans() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "a dump with no reply attributes gets an event message",
            command(BEGIN, &[]),
        ),
        (
            "a dump with no reply attributes gets a short generic header",
            message(&[BEGIN, 1]),
        ),
    ]
}

fn table(name: &str, cases: Vec<(&str, Vec<u8>)>) -> String {
    let (arrays, rows): (Vec<_>, Vec<_>) = cases
        .into_iter()
        .enumerate()
        .map(|(i, (case, bytes))| {
            let bytes = bytes
                .iter()
                .map(|x| format!("{x:#04x}"))
                .collect::<Vec<_>>()
                .join(", ");

            (
                format!("static const unsigned char {name}_{i}[] = {{ {bytes} }};\n"),
                format!("\t{{ \"{case}\", {name}_{i}, sizeof({name}_{i}) }},\n"),
            )
        })
        .unzip();

    format!(
        "{}\nstatic const struct wire {name}[] = {{\n{}}};\n\n",
        arrays.concat(),
        rows.concat()
    )
}

fn c_cases() -> String {
    format!(
        "struct wire {{\n\tconst char *name;\n\tconst unsigned char *data;\n\tsize_t len;\n}};\n\n{}{}{}",
        table("cases", cases()),
        table("get_cases", gets()),
        table("scan_cases", scans())
    )
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn the_generated_reader_reads_hand_made_messages_with_libnl3() {
    let output = run(
        "reader",
        &[
            ("reader", include_str!("reader.yaml")),
            ("watch", include_str!("event.yaml")),
        ],
        &[
            ("cases.h", c_cases()),
            ("main.c", include_str!("drivers/wire.c").to_owned()),
        ],
        &[],
    );

    assert_snapshot!(output);
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn the_generated_reader_reads_the_control_family_of_the_kernel() {
    let output = run(
        "nlctrl",
        &[("nlctrl", include_str!("nlctrl.yaml"))],
        &[("main.c", include_str!("drivers/nlctrl.c").to_owned())],
        &[],
    );

    assert_snapshot!(output);
}

fn sized(case: &str) -> String {
    sized_with(case, "")
}

fn sized_with(case: &str, prefix: &str) -> String {
    let source =
        Source::parse("specs/sized.yaml", include_str!("sized.yaml")).expect("a valid spec");
    let header = |x| {
        configure()
            .sized_reads(["list"])
            .generate(&source, x)
            .expect("a header")
    };

    run(
        &format!("sized-{case}{}", prefix.len()),
        &[],
        &[
            ("linux/sized.h", header(Output::Uapi)),
            ("sized.h", header(Output::User)),
            (
                "main.c",
                format!("{prefix}{}", include_str!("drivers/sized.c")),
            ),
        ],
        &[case],
    )
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_sized_dump_reads_a_record_above_the_buffer_whole() {
    assert_eq!(
        sized("sized-large"),
        "dump: 0, records: 1, data: 1000 bytes, socket open\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_fixed_dump_of_a_record_above_the_buffer_is_eio() {
    assert_eq!(
        sized("fixed-large"),
        "dump: -5, records: 0, data: 0 bytes, socket closed\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_sized_call_that_ends_with_a_kernel_error_turns_the_look_ahead_off_again() {
    assert_eq!(
        sized("after-an-error"),
        "sized do: -1, records: 0, data: 0 bytes, socket open\nfixed dump: -5, records: 0, data: 0 bytes, socket closed\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_sized_dump_of_a_datagram_with_no_message_is_eproto() {
    assert_eq!(
        sized("sized-empty"),
        "dump: -71, records: 0, data: 0 bytes, socket closed\nerror: 0\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_fixed_dump_reads_on_after_a_datagram_with_no_message() {
    assert_eq!(
        sized("fixed-empty"),
        "dump: 0, records: 1, data: 8 bytes, socket open\nerror: 0\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_sock_opens_a_new_socket_after_a_sized_read_with_no_message() {
    assert_eq!(
        sized("after-empty"),
        "dump: -71, records: 0, data: 0 bytes, socket closed\nerror: 0\nfamily: 16, socket open\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_fixed_dump_reads_a_datagram_above_32_kib_whole_with_a_larger_buffer() {
    assert_eq!(
        sized_with("fixed-wide", "#define NETLINKER_BUFFER (2 << 20)\n"),
        "dump: 0, records: 1, data: 60000 bytes, socket open\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_fixed_dump_of_a_datagram_above_the_default_buffer_is_eio() {
    assert_eq!(
        sized_with("fixed-wide", "#define NETLINKER_BUFFER 32768\n"),
        "dump: -5, records: 0, data: 0 bytes, socket closed\n"
    );
}

#[test_case("reply", "reply: 0, error: 0, replies: 1, socket open\n" ; "a do with a reply ends at the reply")]
#[test_case("wrong-seq", "wrong sequence: -5, error: 0, replies: 0, socket closed\n" ; "a wrong sequence number is eio")]
#[test_case("wrong-port", "wrong port: -5, error: 0, replies: 0, socket closed\n" ; "a wrong port is eio")]
#[test_case("stranger", "not the peer: -5, error: 0, replies: 0, socket closed\n" ; "a sender that is not the peer is eio")]
#[test_case("overrun", "overrun: -5, error: 0, replies: 0, socket closed\n" ; "an overrun message is eio")]
#[test_case("short-error", "short error: -5, error: 0, replies: 0, socket closed\n" ; "an error message that is too short is eio")]
#[test_case("stopped", "stopped dump: 1, error: 0, replies: 1, socket closed\nnext request: 16, socket open\n" ; "a read that stopped early closes the socket and the next request opens a new one")]
#[test_case("no-reply", "no reply: -42, error: 0, replies: 0, socket open\nnext do: 0, error: 0, replies: 1, socket open\nsame socket: yes\n" ; "a do with a reply and no answer is enomsg at once and the socket serves the next do")]
#[test_case("no-ack", "no ack: -42, error: 0, replies: 0, socket open\nnext do: 0, error: 0, replies: 0, socket open\nsame socket: yes\n" ; "a do with no reply and no ack is enomsg at once and the socket serves the next do")]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn the_receive_loop_refuses(case: &str, outcome: &str) {
    let output = run(
        &format!("refuse-{case}"),
        &[("batch", include_str!("request.yaml"))],
        &[("main.c", include_str!("drivers/refuse.c").to_owned())],
        &[case],
    );

    assert_eq!(output, outcome);
}

fn request(case: &str) -> String {
    run(
        &format!("request-{case}"),
        &[("batch", include_str!("request.yaml"))],
        &[("main.c", include_str!("drivers/request.c").to_owned())],
        &[case],
    )
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_do_request_above_one_page_reaches_the_peer_whole() {
    assert_eq!(
        request("do-long"),
        "do: 0, error: 0\nnames: 500, bytes: 10500\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_dump_request_above_one_page_reaches_the_peer_whole() {
    assert_eq!(
        request("dump-long"),
        "dump: 0, error: 0\nnames: 500, bytes: 10500\n"
    );
}

#[test_case("dump-clean", "dump: 0, error: 0, interrupted: 0\n" ; "a clean dump")]
#[test_case("dump-interrupted", "dump: -4, error: 0, interrupted: 1\n" ; "a flagged dump that ends clean")]
#[test_case("dump-interrupted-error", "dump: -22, error: -22, interrupted: 1\n" ; "a flagged dump that ends with a kernel error")]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_dump_reports_the_interrupted_flag_in_the_error(case: &str, output: &str) {
    assert_eq!(request(case), output);
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_request_above_the_bound_is_emsgsize_and_the_socket_serves_the_next_call() {
    assert_eq!(
        request("too-wide"),
        "do: -90, error: 0\ndo: 0, error: 0\nnames: 500, bytes: 10500\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_request_below_one_page_has_the_bytes_of_one_put_pass() {
    let names = (0..3)
        .map(|i| attribute(1, format!("target-{i:013}\0").as_bytes()))
        .collect::<Vec<_>>();

    let bytes = header(1, 0, &[vec![1, 1, 0, 0], names.concat()].concat());

    assert_eq!(
        request("small"),
        format!("do: 0, error: 0\n{}\n", hex(&bytes))
    );
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|x| format!("{x:02x}")).collect()
}

fn empty_nest(kind: u16) -> String {
    let mut body = vec![PUT, 1, 0, 0];

    netlinker::Nest::begin(&mut body, kind)
        .end(&mut body)
        .expect("an empty nest");

    format!("do: 0, error: 0\n{}\n", hex(&header(5, 0, &body)))
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn an_empty_request_nest_goes_out_as_its_header_alone() {
    assert_eq!(request("empty-nest"), empty_nest(INNER));
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn an_empty_item_of_a_multi_nest_goes_out_as_its_header_alone() {
    assert_eq!(request("empty-multi-nest"), empty_nest(INNERS));
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn the_size_function_gives_the_bytes_that_the_put_adds_for_each_kind() {
    assert_eq!(
        request("sizes"),
        "fixed: 8 8\nbe16: 8 8\nbe32: 8 8\nflag: 4 4\nstring: 12 12\nbinary: 12 12\nnest: 12 12\n\
         multi string: 56 56\nmulti scalar: 24 24\nmulti nest: 16 16\neach: 160 160\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_request_of_exactly_the_bound_goes_out() {
    assert_eq!(request("at-bound"), "do: 0, error: 0\nsent: 32768\n");
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_request_one_aligned_step_above_the_bound_is_emsgsize() {
    assert_eq!(request("above-bound"), "do: -90, error: 0\nsent: -1\n");
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_length_or_a_count_that_would_wrap_is_emsgsize() {
    assert_eq!(
        request("wrap"),
        "length: size above the bound: 1, do: -90, error: 0, sent: -1\n\
         count: size above the bound: 1, do: -90, error: 0, sent: -1\n"
    );
}

#[test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
fn a_uint_or_sint_that_fits_32_bits_is_put_in_4_bytes() {
    let output = run(
        "widths",
        &[("reader", include_str!("reader.yaml"))],
        &[("main.c", include_str!("drivers/widths.c").to_owned())],
        &[],
    );

    assert_eq!(
        output,
        "uint 4294967295: 4\nuint 4294967296: 8\nsint -2147483648: 4\nsint -2147483649: 8\n"
    );
}
