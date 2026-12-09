#![cfg(target_os = "linux")]

use insta::assert_snapshot;
use netlinker::{
    Client, Error, Family, Place, RawRequest, Request, Socket, SocketOptions, Transport,
};
use netlinker_c::from_settings;
use netlinker_fixtures::{
    hush::{EchoRequest, HushClient, MuteRequest},
    raw, scratch,
    tally::{
        Get, GetDoRequest, GetDumpRequest, Mode, Peer, Sample, Tally, TallyClient, Via, ViaOneOf,
        Walk,
    },
};
use std::{
    collections::BTreeSet,
    env::{self, VarError},
    fmt::Display,
    fs,
    net::Ipv4Addr,
    process::Command,
    thread,
};
use test_case::test_case;

const ID: u16 = 2;
const MODE: u16 = 7;
const TAG: u16 = 8;
const UNKNOWN: u16 = 99;
const OUT_OF_ENUM: u8 = 3;
const RECEIVE_BUFFER: usize = 8192;
const ENOENT: i32 = 2;
const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
const CLOSED_DUMPS: usize = 200;
const CALLERS: usize = 8;
const TAGS: u32 = 1000;
const TABLE: &str = "NETLINKER_LIVE_TABLE";
const SETTINGS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/module/tally.settings.yaml"
);
const HUSH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/module/hush.settings.yaml"
);

#[derive(Clone, Copy)]
enum Case {
    One,
    Each,
    Busy,
    Reset,
    Walk(fn(&Walk) -> String),
    Sample,
    Count,
    IdZero,
    LimitLow,
    OffsetHigh,
    NoSuchId,
    Hush,
}

struct Counted {
    socket: Socket,
    reads: usize,
}

impl Transport for Counted {
    async fn send(&mut self, datagram: &[u8]) -> Result<(), Error> {
        self.socket.send(datagram).await
    }

    async fn recv(&mut self, buf: &mut Vec<u8>) -> Result<(), Error> {
        self.reads += 1;

        self.socket.recv(buf).await
    }
}

async fn loaded<T: Transport>(mut genl: Client<T>) -> Client<T> {
    match genl.family_id(Tally::NAME).await {
        Err(Error::NoFamily { .. }) => panic!(
            "the kernel has no tally family: load the module first, as `Running the module test` in netlinker-c/README.md says"
        ),
        Err(e) => panic!("the lookup of the tally family failed: {e}"),
        Ok(_) => genl,
    }
}

async fn connect() -> Client<Socket> {
    loaded(Client::connect().expect("a generic netlink socket")).await
}

fn list<T: Display>(xs: impl IntoIterator<Item = T>) -> String {
    let xs: Vec<String> = xs.into_iter().map(|x| x.to_string()).collect();

    format!("[{}]", xs.join(", "))
}

fn or_none<T: Display>(x: Option<T>) -> String {
    x.map_or_else(|| "none".to_owned(), |x| x.to_string())
}

fn peer(x: &Peer) -> Ipv4Addr {
    Ipv4Addr::from(x.addr)
}

fn via(x: &Via) -> String {
    match ViaOneOf::try_from(x.clone()) {
        Ok(ViaOneOf::Peer(x)) => format!("peer {}", peer(&x)),
        Ok(ViaOneOf::Port(x)) => format!("port {x}"),
        Err(e) => e.to_string(),
    }
}

fn tally(x: &Get<'_>) -> String {
    format!(
        "id {}, name {}, mode {}, limit {}, note {}, peer {}, via {}, tags {}\n",
        x.id,
        x.name,
        x.mode.name(),
        or_none(x.limit),
        or_none(x.note),
        peer(&x.peer),
        via(&x.via),
        list(&x.tag)
    )
}

fn walk(x: &Walk) -> String {
    format!(
        "tags {}, peers {}\n",
        list(&x.tag),
        list(x.peers.iter().map(peer))
    )
}

fn hosts(x: &Walk) -> String {
    format!("hosts {}\n", list(x.hosts.iter().map(peer)))
}

fn sample(x: &Sample<'_>) -> String {
    format!(
        "small {}, half {}, word {}, size {}, delta {}, shift {}, offset {}, balance {}, count {}, change {}, live {}, port {}, addr {}, label {}, blob {}\n",
        x.small,
        x.half,
        x.word,
        x.size,
        x.delta,
        x.shift,
        x.offset,
        x.balance,
        x.count,
        x.change,
        x.live,
        x.port,
        Ipv4Addr::from(x.addr),
        x.label,
        list(x.blob)
    )
}

fn ids(xs: &[u32]) -> String {
    let n = u32::try_from(xs.len()).expect("a count of ids");

    format!(
        "{} records, in order: {}\n",
        xs.len(),
        xs.iter().copied().eq(1..=n)
    )
}

async fn tallies(request: &GetDumpRequest) -> Result<String, Error> {
    let mut genl = connect().await;
    let mut client = TallyClient::new(&mut genl);
    let mut xs = client.get_dump(request).await?;
    let mut text = String::new();

    while let Some(x) = xs.next().await? {
        text.push_str(&tally(&x));
    }

    Ok(text)
}

async fn get(request: &GetDoRequest) -> Result<String, Error> {
    let mut genl = connect().await;

    TallyClient::new(&mut genl)
        .get(request)
        .await
        .map(|x| tally(&x))
}

fn one(id: u32) -> GetDoRequest {
    GetDoRequest {
        id,
        peer: None,
        limit: None,
        offset: None,
        mode: None,
    }
}

async fn walks(render: fn(&Walk) -> String) -> Result<String, Error> {
    let mut genl = connect().await;
    let mut client = TallyClient::new(&mut genl);
    let mut xs = client.walk_dump().await?;
    let mut text = String::new();

    while let Some(x) = xs.next().await? {
        text.push_str(&render(&x));
    }

    Ok(text)
}

async fn counting() -> Client<Counted> {
    let socket = Client::connect_with(SocketOptions::default().receive_buffer(RECEIVE_BUFFER))
        .expect("a generic netlink socket")
        .into_transport();

    loaded(Client::new(Counted { socket, reads: 0 })).await
}

async fn counted() -> Result<(String, usize), Error> {
    let mut genl = counting().await;
    let before = genl.transport().reads;
    let mut client = TallyClient::new(&mut genl);
    let mut xs = client.count_dump().await?;
    let mut seen = vec![];

    while let Some(x) = xs.next().await? {
        seen.push(x.id);
    }

    Ok((ids(&seen), genl.transport().reads - before))
}

async fn tagged() -> Result<String, Error> {
    let mut genl = counting().await;
    let before = genl.transport().reads;
    let mut client = TallyClient::new(&mut genl);

    let request = GetDumpRequest {
        mode: None,
        tag: (1..=TAGS).collect(),
    };

    let mut xs = client.get_dump(&request).await?;
    let mut seen = vec![];

    while let Some(x) = xs.next().await? {
        seen.push(x.tag);
    }

    let reads = genl.transport().reads - before;

    Ok(format!(
        "{} records, one tag each, in order: {}\nseveral reads: {}\n",
        seen.len(),
        seen.into_iter().eq((1..=TAGS).map(|x| vec![x])),
        reads > 2
    ))
}

async fn first_count() -> Result<Option<u32>, Error> {
    let mut genl = connect().await;
    let mut client = TallyClient::new(&mut genl);
    let mut xs = client.count_dump().await?;

    xs.next().await.map(|x| x.map(|x| x.id))
}

fn caller() -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");

    let request = one(1);

    runtime.block_on(async {
        let (dump, call) = tokio::join!(counted(), get(&request));

        format!("{}{}", rendered(dump.map(|(x, _)| x)), rendered(call))
    })
}

async fn rust(case: Case) -> Result<String, Error> {
    match case {
        Case::One => get(&one(1)).await,
        Case::Each => {
            tallies(&GetDumpRequest {
                mode: None,
                tag: vec![],
            })
            .await
        }
        Case::Busy => {
            tallies(&GetDumpRequest {
                mode: Some(Mode::Busy),
                tag: vec![],
            })
            .await
        }
        Case::Reset => {
            let mut genl = connect().await;

            TallyClient::new(&mut genl)
                .reset()
                .await
                .map(|()| "acknowledged\n".to_owned())
        }
        Case::Walk(render) => walks(render).await,
        Case::Sample => {
            let mut genl = connect().await;

            TallyClient::new(&mut genl)
                .sample()
                .await
                .map(|x| sample(&x))
        }
        Case::Count => counted().await.map(|(x, _)| x),
        Case::IdZero => get(&one(0)).await,
        Case::LimitLow => {
            get(&GetDoRequest {
                limit: Some(5),
                ..one(1)
            })
            .await
        }
        Case::OffsetHigh => {
            get(&GetDoRequest {
                offset: Some(0),
                ..one(1)
            })
            .await
        }
        Case::NoSuchId => get(&one(9)).await,
        Case::Hush => hush().await,
    }
}

async fn hush() -> Result<String, Error> {
    let mut genl = connect().await;
    let mut hush = HushClient::new(&mut genl);

    let mute = match hush.mute(&MuteRequest { id: 5 }).await {
        Err(Error::NoReply) => "no reply".to_owned(),
        x => format!("{x:?}"),
    };

    let echo = hush.echo(&EchoRequest { id: 6 }).await?;

    Ok(format!(
        "mute: {mute}\necho: id {}\nsame socket: yes\n",
        echo.id
    ))
}

fn rendered(x: Result<String, Error>) -> String {
    match x {
        Ok(x) => x,
        Err(Error::Kernel {
            errno,
            message: Some(text),
            ..
        }) => format!("errno {errno}: {text}\n"),
        Err(e) => format!("{e}\n"),
    }
}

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

fn c(case: &str) -> String {
    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), &format!("live-{case}"));

    for x in ["linux", "tally", "hush"] {
        fs::create_dir_all(dir.join(x)).expect("a scratch directory");
    }

    for x in [SETTINGS, HUSH] {
        from_settings(x)
            .expect("a valid settings file")
            .write(&dir)
            .expect("the headers of the family");
    }

    let program = dir.join("driver");

    let build = Command::new("cc")
        .args(["-std=gnu11", "-Wall", "-Wextra", "-Werror"])
        .arg(format!("-I{}", dir.display()))
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/drivers/tally.c"
        ))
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
        .arg(case)
        .output()
        .expect("the C program runs");

    assert!(x.status.success(), "{}", String::from_utf8_lossy(&x.stderr));

    String::from_utf8(x.stdout).expect("the C program writes text")
}

fn refused(errno: i32, text: &str) -> Error {
    Error::Kernel {
        errno,
        message: Some(text.to_owned()),
        place: Place::ErrorMessage,
    }
}

fn by_table(genl_ops: &'static str, split: &'static str) -> &'static str {
    match env::var(TABLE) {
        Err(VarError::NotPresent) => genl_ops,
        Ok(x) if x == "split" => split,
        x => panic!("{TABLE} is unset or split, not {x:?}"),
    }
}

async fn raw_get(attributes: &[u8]) -> Option<Error> {
    let mut genl = connect().await;
    let family = genl.family_id(Tally::NAME).await.expect("the tally family");

    let request = RawRequest::call(
        family,
        <GetDoRequest as Request>::COMMAND,
        Tally::VERSION,
        attributes,
    );

    let mut replies = genl.raw(&request).await.expect("a sent request");

    replies.next().await.err()
}

async fn raw_dump(attributes: &[u8]) -> Option<Error> {
    let mut genl = connect().await;
    let family = genl.family_id(Tally::NAME).await.expect("the tally family");

    let request = RawRequest::dump(
        family,
        <GetDumpRequest as Request>::COMMAND,
        Tally::VERSION,
        attributes,
    );

    let mut replies = genl.raw(&request).await.expect("a sent dump");

    replies.next().await.err()
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_do_gets_the_record_of_one_tally() {
    assert_snapshot!(rust(Case::One).await.expect("a tally"), @"id 1, name one, mode idle, limit 200000, note first, peer 10.0.0.1, via peer 10.0.0.9, tags [7, 8]");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_gets_each_tally_after_the_event() {
    assert_snapshot!(rust(Case::Each).await.expect("each tally"), @r"
    id 1, name one, mode idle, limit 200000, note first, peer 10.0.0.1, via peer 10.0.0.9, tags [7, 8]
    id 2, name two, mode busy, limit none, note none, peer 10.0.0.2, via port 8080, tags []
    id 3, name three, mode busy, limit 300000, note none, peer 10.0.0.3, via port 8080, tags [9]
    ");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_with_a_filter_gets_the_tallies_of_one_mode() {
    assert_snapshot!(rust(Case::Busy).await.expect("the busy tallies"), @r"
    id 2, name two, mode busy, limit none, note none, peer 10.0.0.2, via port 8080, tags []
    id 3, name three, mode busy, limit 300000, note none, peer 10.0.0.3, via port 8080, tags [9]
    ");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn the_first_message_of_a_dump_is_the_event() {
    let mut genl = connect().await;
    let family = genl.family_id(Tally::NAME).await.expect("the tally family");

    let request = RawRequest::dump(
        family,
        <GetDumpRequest as Request>::COMMAND,
        Tally::VERSION,
        &[],
    );

    let mut replies = genl.raw(&request).await.expect("a sent dump");
    let first = format!("{:?}", replies.next().await);

    assert_snapshot!(first, @"Ok(Some(Message { command: 6, version: 1, attributes: [8, 0, 2, 0, 1, 0, 0, 0] }))");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_do_with_no_reply_is_acknowledged() {
    assert_eq!(rust(Case::Reset).await, Ok("acknowledged\n".to_owned()));
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_of_pushed_lists_gets_each_tag_and_peer() {
    assert_snapshot!(rust(Case::Walk(walk)).await.expect("a walk"), @"tags [7, 8], peers [10.0.0.1, 10.0.0.2]");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_of_a_list_put_by_value_gets_each_host() {
    assert_snapshot!(rust(Case::Walk(hosts)).await.expect("a walk"), @"hosts [10.0.0.1, 10.0.0.2]");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_do_gets_one_value_of_each_type() {
    assert_snapshot!(rust(Case::Sample).await.expect("a sample"), @"small 200, half 60000, word 4000000000, size 1099511627776, delta -8, shift -16000, offset -2000000000, balance -1099511627776, count 8589934592, change -9, live true, port 8080, addr 192.168.1.2, label every kind, blob [1, 2, 3]");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_larger_than_a_message_resumes_over_several_reads() {
    let (records, reads) = counted().await.expect("each counted tally");

    // One read can hold only the end of the dump, so a dump that resumed takes more than two.
    assert_snapshot!(format!("{records}several reads: {}", reads > 2), @r"
    2000 records, in order: true
    several reads: true
    ");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_driven_by_a_request_list_resumes_its_cursor_over_several_reads() {
    // One read can hold only the end of the dump, so more than two mean that it resumed from its cursor.
    assert_snapshot!(tagged().await.expect("a reply for each tag"), @r"
    1000 records, one tag each, in order: true
    several reads: true
    ");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn an_id_below_its_min_is_refused() {
    assert_eq!(
        rust(Case::IdZero).await,
        Err(refused(ERANGE, "integer out of range"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_limit_below_its_full_range_is_refused() {
    assert_eq!(
        rust(Case::LimitLow).await,
        Err(refused(ERANGE, "integer out of range"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn an_offset_above_its_signed_range_is_refused() {
    assert_eq!(
        rust(Case::OffsetHigh).await,
        Err(refused(ERANGE, "integer out of range"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_handler_error_gives_the_text_of_the_handler() {
    assert_eq!(
        rust(Case::NoSuchId).await,
        Err(refused(ENOENT, "no tally has this id"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_mode_out_of_the_enum_is_refused() {
    let attributes = [raw(ID, &1_u32.to_ne_bytes()), raw(MODE, &[OUT_OF_ENUM])].concat();

    assert_eq!(
        raw_get(&attributes).await,
        Some(refused(ERANGE, "integer out of range"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn an_unknown_attribute_is_refused() {
    let attributes = [raw(ID, &1_u32.to_ne_bytes()), raw(UNKNOWN, &[])].concat();

    assert_eq!(
        raw_get(&attributes).await,
        Some(refused(
            EINVAL,
            by_table("unknown attribute", "Unknown attribute type")
        ))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn an_attribute_of_the_set_that_the_request_does_not_name_is_refused() {
    let attributes = [
        raw(ID, &1_u32.to_ne_bytes()),
        raw(TAG, &1_u32.to_ne_bytes()),
    ]
    .concat();

    assert_eq!(
        raw_get(&attributes).await,
        Some(refused(
            EINVAL,
            by_table("unknown attribute", "Unknown attribute type")
        ))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_filter_out_of_the_enum_is_refused_by_the_start_hook() {
    assert_eq!(
        raw_dump(&raw(MODE, &[OUT_OF_ENUM])).await,
        Some(refused(ERANGE, "integer out of range"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn an_attribute_that_the_dump_request_does_not_have_is_refused_by_the_reader() {
    assert_eq!(
        raw_dump(&raw(ID, &1_u32.to_ne_bytes())).await,
        Some(refused(
            EINVAL,
            by_table("unknown attribute", "Unsupported attribute")
        ))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_mode_twice_in_the_dump_request_is_refused_by_the_reader() {
    let attributes = [raw(MODE, &[1]), raw(MODE, &[2])].concat();

    assert_eq!(
        raw_dump(&attributes).await,
        Some(refused(EINVAL, "duplicate attribute"))
    );
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_dump_closed_after_its_first_record_gives_that_record_each_time() {
    let mut wrong = vec![];

    for _ in 0..CLOSED_DUMPS {
        let first = first_count().await;

        if first != Ok(Some(1)) {
            wrong.push(first);
        }
    }

    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
fn callers_in_parallel_each_get_the_dump_and_the_record() {
    let seen: BTreeSet<String> = thread::scope(|s| {
        let callers: Vec<_> = (0..CALLERS).map(|_| s.spawn(caller)).collect();

        callers
            .into_iter()
            .map(|x| x.join().expect("a caller that did not panic"))
            .collect()
    });

    assert_snapshot!(seen.into_iter().collect::<String>(), @r"
    2000 records, in order: true
    id 1, name one, mode idle, limit 200000, note first, peer 10.0.0.1, via peer 10.0.0.9, tags [7, 8]
    ");
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_do_with_no_answer_is_no_reply_and_the_socket_serves_the_next_do() {
    assert_snapshot!(rust(Case::Hush).await.expect("an echo after the mute"), @r"
    mute: no reply
    echo: id 6
    same socket: yes
    ");
}

#[test_case(Case::One, "one")]
#[test_case(Case::Each, "each")]
#[test_case(Case::Busy, "busy")]
#[test_case(Case::Reset, "reset")]
#[test_case(Case::Walk(walk), "walk")]
#[test_case(Case::Walk(hosts), "hosts")]
#[test_case(Case::Sample, "sample")]
#[test_case(Case::Count, "count")]
#[test_case(Case::IdZero, "id-zero")]
#[test_case(Case::LimitLow, "limit-low")]
#[test_case(Case::OffsetHigh, "offset-high")]
#[test_case(Case::NoSuchId, "no-such-id")]
#[test_case(Case::Hush, "hush")]
#[tokio::test]
#[ignore = "needs the tally module loaded and libnl3; CI loads it in the Kernel Module job"]
async fn the_c_client_reads_what_the_rust_client_reads(case: Case, name: &str) {
    let rust = rendered(rust(case).await);

    assert_eq!(c(name), rust);
}
