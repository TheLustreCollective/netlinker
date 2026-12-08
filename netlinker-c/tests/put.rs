use netlinker::{Decode, Encode};
use netlinker_c::{Builder, Output, Source, configure};
use netlinker_fixtures::{
    scratch,
    stock::{
        Bin, Flags, Get, Lists, Optionals, Orders, Owner, Owners, Route, RouteOneOf, Routes, Shelf,
        State, States, Texts, Varied, Widths, Wire,
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};
use test_case::test_case;

const OPTIONAL: [&str; 7] = [
    "optionals.weight",
    "optionals.note",
    "optionals.extra",
    "optionals.parent",
    "owner.alias",
    "route.wire",
    "route.hops",
];

const FAMILY: u16 = 32;
const MULTI: u16 = 2;
const ROOM: usize = 4096;

const WIDTHS: u8 = 1;
const VARIED: u8 = 2;
const STATES: u8 = 3;
const FLAGS: u8 = 4;
const TEXTS: u8 = 5;
const ORDERS: u8 = 6;
const OWNERS: u8 = 7;
const OPTIONALS: u8 = 8;
const ROUTES: u8 = 9;
const LISTS: u8 = 10;
const GET: u8 = 11;
const BEGIN: u8 = 12;
const NOTICE: u8 = 13;

const PUSH: [&str; 4] = ["lists.tag", "lists.label", "lists.shelf", "shelf.bin"];

fn stock() -> Builder {
    OPTIONAL
        .into_iter()
        .fold(configure(), Builder::optional)
        .one_of("route")
        .reply_header("stock_nl_reply.h")
}

fn build(name: &str, builder: &Builder) -> PathBuf {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let dir = scratch(
        env!("CARGO_TARGET_TMPDIR"),
        &format!("{name}-driver-{}", std::process::id()),
    );

    let source = Source::parse("tests/reply/stock.yaml", include_str!("reply/stock.yaml"))
        .expect("a valid spec");

    for (path, x) in [
        ("linux/stock.h", Output::Uapi),
        ("stock_nl_reply.h", Output::Reply),
        ("stock_nl_family.h", Output::Family),
    ] {
        let path = dir.join(path);

        fs::create_dir_all(path.parent().expect("a parent directory"))
            .expect("a scratch directory");
        fs::write(path, builder.generate(&source, x).expect("a header")).expect("a scratch file");
    }

    let program = dir.join("driver");

    let build = Command::new("cc")
        .args(["-std=gnu11", "-pedantic", "-Wall", "-Wextra", "-Werror"])
        .arg(format!("-I{}", dir.display()))
        .arg(format!("-I{}", tests.join("standin").display()))
        .arg(tests.join(format!("drivers/{name}.c")))
        .arg("-o")
        .arg(&program)
        .output()
        .expect("the C compiler runs");

    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    program
}

fn driver() -> &'static Path {
    static DRIVER: OnceLock<PathBuf> = OnceLock::new();

    DRIVER.get_or_init(|| build("reply", &stock()))
}

fn pusher() -> &'static Path {
    static DRIVER: OnceLock<PathBuf> = OnceLock::new();

    DRIVER.get_or_init(|| build("push", &PUSH.into_iter().fold(stock(), Builder::push)))
}

fn drive(driver: &Path, case: &str, room: usize, strict: bool) -> String {
    let x = Command::new(driver)
        .args([case, &room.to_string(), &u8::from(strict).to_string()])
        .output()
        .expect("the driver runs");

    assert!(x.status.success(), "the driver does not know `{case}`");

    String::from_utf8(x.stdout).expect("the driver writes text")
}

fn run(case: &str, room: usize, strict: bool) -> String {
    drive(driver(), case, room, strict)
}

fn push(case: &str, room: usize) -> String {
    drive(pusher(), case, room, false)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|x| format!("{x:02x}")).collect()
}

fn shown(result: &str, bytes: &[u8]) -> String {
    format!("result: {result}\n{}\n", hex(bytes))
}

fn message(flags: u16, command: u8, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(20 + body.len()).expect("a short message");

    [
        len.to_ne_bytes().as_slice(),
        &FAMILY.to_ne_bytes(),
        &flags.to_ne_bytes(),
        &9_u32.to_ne_bytes(),
        &77_u32.to_ne_bytes(),
        &[command, 1, 0, 0],
        body,
    ]
    .concat()
}

fn begin() -> Vec<u8> {
    message(MULTI, BEGIN, &[])
}

fn dump(command: u8, body: &[u8]) -> Vec<u8> {
    [begin(), message(MULTI, command, body)].concat()
}

fn encode(x: &impl Encode) -> Vec<u8> {
    let mut buf = vec![];

    x.encode(&mut buf).expect("an encoded record");
    buf
}

fn widths() -> Widths {
    Widths {
        small: 0x12,
        half: 0x3456,
        id: 0x789a_bcde,
        size: 0x0102_0304_0506_0708,
        delta: -2,
        shift: -300,
        offset: -70000,
        balance: -5_000_000_000,
    }
}

fn owners(alias: Option<&str>) -> Vec<u8> {
    encode(&Owners {
        id: 5,
        owner: Owner { uid: 1000, alias },
    })
}

fn optionals(all: bool) -> Vec<u8> {
    encode(&Optionals {
        weight: all.then_some(5),
        note: all.then_some("n"),
        extra: all.then_some(&[0xff][..]),
        parent: all.then_some(Owner {
            uid: 1,
            alias: None,
        }),
    })
}

fn routes(wire: Option<Wire>, hops: Option<u8>) -> Vec<u8> {
    encode(&Routes {
        route: Route { wire, hops },
    })
}

fn lists() -> Vec<u8> {
    encode(&Lists {
        tag: vec![1, 2, 3],
        label: vec!["a", "bc"],
        shelf: vec![
            Shelf {
                row: 1,
                slot: vec![7],
                bin: vec![Bin { id: 9 }, Bin { id: 10 }],
            },
            Shelf {
                row: 2,
                slot: vec![],
                bin: vec![],
            },
        ],
    })
}

fn get() -> Vec<u8> {
    encode(&Get {
        id: 4,
        name: "four",
        tag: vec![5, 6],
    })
}

fn notice() -> Vec<u8> {
    let mut buf = vec![];

    netlinker::put(&mut buf, 4, &12_u32.to_ne_bytes()).expect("an attribute");
    buf
}

#[test_case("widths", WIDTHS, encode(&widths()) ; "fixed widths and 64-bit values")]
#[test_case("varied", VARIED, encode(&Varied { count: 7, change: -7 }) ; "variable widths that fit 32 bits")]
#[test_case("varied:large", VARIED, encode(&Varied { count: 1 << 40, change: -(1 << 40) }) ; "variable widths above 32 bits")]
#[test_case("states", STATES, encode(&States { state: State::Gone }) ; "an enum")]
#[test_case("flags:on", FLAGS, encode(&Flags { id: 3, live: true }) ; "a flag that is set")]
#[test_case("flags:off", FLAGS, encode(&Flags { id: 3, live: false }) ; "a flag that is not set")]
#[test_case("texts", TEXTS, encode(&Texts { name: "hello", blob: &[1, 2, 3] }) ; "a string and a binary")]
#[test_case("orders", ORDERS, encode(&Orders { port: 0x1234, addr: 0x0a00_0001 }) ; "big-endian values")]
#[test_case("owners", OWNERS, owners(Some("root")) ; "a nest")]
#[test_case("owners:bare", OWNERS, owners(None) ; "a nest with an absent optional pointer")]
#[test_case("optionals:all", OPTIONALS, optionals(true) ; "each optional present")]
#[test_case("optionals:none", OPTIONALS, optionals(false) ; "each optional absent")]
#[test_case("routes", ROUTES, routes(Some(Wire { port: 80 }), None) ; "a one_of nest variant")]
#[test_case("routes:hops", ROUTES, routes(None, Some(3)) ; "a one_of scalar variant")]
#[test_case("lists", LISTS, lists() ; "a list of each kind")]
#[test_case("lists:empty", LISTS, vec![] ; "empty lists")]
#[test_case("get", GET, get() ; "a dump reply")]
#[test_case("notice", NOTICE, notice() ; "an event")]
fn a_dump_message_has_the_bytes_of_the_rust_encoder(case: &str, command: u8, body: Vec<u8>) {
    assert_eq!(run(case, ROOM, false), shown("0", &dump(command, &body)));
}

#[test]
fn an_event_with_no_attributes_is_its_header_alone() {
    assert_eq!(run("begin", ROOM, false), shown("0", &begin()));
}

#[test]
fn a_do_reply_has_the_bytes_of_the_rust_encoder() {
    assert_eq!(
        run("get-do", ROOM, false),
        shown("0", &message(0, GET, &get()))
    );
}

#[test]
fn a_do_reply_that_does_not_fit_is_emsgsize_and_sends_nothing() {
    assert_eq!(
        run("get-do", get().len() - 1, false),
        shown("EMSGSIZE", &[])
    );
}

#[test_case("widths", WIDTHS, encode(&widths()) ; "a scalar")]
#[test_case("owners", OWNERS, owners(Some("root")) ; "a field of a nest")]
#[test_case("lists", LISTS, lists() ; "a list item")]
fn a_put_that_does_not_fit_is_emsgsize_and_leaves_the_buffer_as_it_was(
    case: &str,
    command: u8,
    body: Vec<u8>,
) {
    let room = dump(command, &body).len() - 1;

    assert_eq!(run(case, room, false), shown("EMSGSIZE", &begin()));
}

#[test]
fn a_nest_that_does_not_fit_is_emsgsize_and_leaves_the_buffer_as_it_was() {
    let nest = owners(Some("root")).len() - 8;

    assert_eq!(
        run("nest", begin().len() + nest - 1, false),
        shown("EMSGSIZE", &begin())
    );
}

#[test_case("texts:null" ; "a required string")]
#[test_case("owners:null" ; "a required nest")]
#[test_case("routes:null" ; "the nest of a one_of variant")]
#[test_case("routes:zero" ; "a one_of kind of no variant")]
#[test_case("lists:null" ; "a list with no step")]
fn a_null_required_value_is_einval_and_leaves_the_buffer_as_it_was(case: &str) {
    assert_eq!(run(case, ROOM, false), shown("EINVAL", &begin()));
}

#[test]
fn the_error_of_a_step_is_returned_and_leaves_the_buffer_as_it_was() {
    assert_eq!(run("lists:fail", ROOM, false), shown("EIO", &begin()));
}

fn payload(output: &str) -> Vec<u8> {
    let text = output.lines().nth(1).expect("a line of bytes");

    (0..text.len())
        .step_by(2)
        .filter_map(|i| text.get(i..i + 2))
        .map(|x| u8::from_str_radix(x, 16).expect("a hex byte"))
        .skip(begin().len() + 20)
        .collect()
}

#[test_case("routes", RouteOneOf::Wire(Wire { port: 80 }) ; "a nest")]
#[test_case("routes:hops", RouteOneOf::Hops(3) ; "a scalar")]
fn a_one_of_record_writes_one_variant(case: &str, variant: RouteOneOf) {
    let bytes = payload(&run(case, ROOM, false));

    let x = Routes::decode(&bytes).and_then(|x| RouteOneOf::try_from(x.route));

    assert_eq!(x, Ok(variant));
}

#[test]
fn a_host_with_strict_alignment_gets_a_pad_before_each_64_bit_value_that_needs_one() {
    let unpadded = encode(&widths()).len();

    assert_eq!(payload(&run("widths", ROOM, true)).len(), unpadded + 8);
}

#[test]
fn the_rust_decoder_reads_the_padded_record() {
    let bytes = payload(&run("widths", ROOM, true));

    assert_eq!(Widths::decode(&bytes), Ok(widths()));
}

#[test_case("lists" ; "items")]
#[test_case("lists:empty" ; "no item")]
fn a_pushed_list_has_the_bytes_of_the_pulled_list(case: &str) {
    assert_eq!(push(case, ROOM), run(case, ROOM, false));
}

#[test_case("lists", lists() ; "items")]
#[test_case("lists:empty", vec![] ; "no item")]
fn a_pushed_list_has_the_bytes_of_the_rust_encoder(case: &str, body: Vec<u8>) {
    assert_eq!(push(case, ROOM), shown("0", &dump(LISTS, &body)));
}

const TAG: usize = 8;
const LABELS: usize = 16;
const BIN: usize = 12;
const SHELF: usize = 4 + 8 + 8;

#[test_case(TAG + 7 ; "the second scalar item")]
#[test_case(3 * TAG + LABELS + SHELF + BIN + 11 ; "the second item of a list in a pushed item")]
#[test_case(lists().len() - 1 ; "the last nest item")]
fn a_pushed_item_that_does_not_fit_is_emsgsize_and_leaves_the_buffer_as_it_was(body: usize) {
    let room = begin().len() + 20 + body;

    assert_eq!(push("lists", room), shown("EMSGSIZE", &begin()));
}

#[test]
fn the_error_of_each_is_returned_and_leaves_the_buffer_as_it_was() {
    assert_eq!(push("lists:fail", ROOM), shown("EIO", &begin()));
}

#[test]
fn a_pushed_list_with_no_each_is_einval_and_leaves_the_buffer_as_it_was() {
    assert_eq!(push("lists:null", ROOM), shown("EINVAL", &begin()));
}
