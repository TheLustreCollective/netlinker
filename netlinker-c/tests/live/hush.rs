use crate::{by_table, driver, list, or_none, rendered};
use netlinker::{Client, Error, Family, RawRequest, Request, Socket, Transport};
use netlinker_fixtures::{
    datagram::REQUEST,
    hush::{
        BlobRequest, BulkRequest, EchoRequest, Hush, HushClient, MarkRequest, MuteRequest, Peer,
        Sample, Show, ShowRequest, TwiceRequest,
    },
    raw,
};
use std::{net::Ipv4Addr, thread};
use test_case::test_case;

const ID: u16 = 2;
const UNKNOWN: u16 = 99;
const ROW: u32 = 1000;
const CALLERS: u32 = 8;
const EACH: u32 = 100;

#[derive(Clone, Copy, Debug)]
enum Case {
    Missing,
    Flags,
    ShowOdd,
    ShowEven,
    Fails,
    OutOfRange,
    Unknown,
    Sample,
    Large,
    Row,
    Parallel,
    Dumps,
    Twice,
}

type Hushed<'c> = HushClient<'c, Socket>;

fn connect() -> Client<Socket> {
    Client::connect().expect("a generic netlink socket")
}

fn peer(x: &Peer) -> Ipv4Addr {
    Ipv4Addr::from(x.addr)
}

fn show(x: &Show<'_>) -> String {
    format!(
        "id {}, note {}, peer {}, tags {}, peers {}, hosts {}\n",
        x.id,
        or_none(x.note),
        or_none(x.peer.as_ref().map(peer)),
        list(&x.tag),
        list(x.peers.iter().map(peer)),
        list(x.hosts.iter().map(peer))
    )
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

fn data(name: &str, id: u32, bytes: &[u8]) -> String {
    let ordered = bytes
        .iter()
        .zip((0..=u8::MAX).cycle())
        .all(|(x, y)| *x == y);

    format!(
        "{name}: id {id}, {} bytes, in order: {ordered}\n",
        bytes.len()
    )
}

async fn echoed(hush: &mut Hushed<'_>, name: &str, id: u32) -> Result<String, Error> {
    match hush.echo(&EchoRequest { id }).await {
        Err(Error::WrongSequence { .. }) => Ok(format!("{name}: refused\n")),
        x => x.map(|x| format!("{name}: id {}\n", x.id)),
    }
}

async fn missing() -> Result<String, Error> {
    let mut genl = connect();
    let mut hush = HushClient::new(&mut genl);

    let mute = match hush.mute(&MuteRequest { id: 5 }).await {
        Err(Error::NoReply) => "no reply",
        _ => "an answer",
    };

    let echo = echoed(&mut hush, "echo", 6).await?;

    Ok(format!("mute: {mute}\n{echo}same socket: yes\n"))
}

async fn flags() -> Result<String, Error> {
    let mut genl = connect();
    let mut hush = HushClient::new(&mut genl);

    let first = hush.echo(&EchoRequest { id: 1 }).await?.flags;

    hush.mark(&MarkRequest { id: 1 }).await?;

    let x = hush.echo(&EchoRequest { id: 2 }).await?;

    Ok(format!(
        "echo: flags {first:#x}\nmark: acknowledged\necho: flags {:#x}, mark flags {:#x}\n",
        x.flags, x.marked
    ))
}

async fn shown(id: u32) -> Result<String, Error> {
    let mut genl = connect();

    HushClient::new(&mut genl)
        .show(&ShowRequest { id })
        .await
        .map(|x| show(&x))
}

async fn unknown() -> Result<String, Error> {
    let mut genl = connect();
    let family = genl.family_id(Hush::NAME).await?;
    let attributes = [raw(ID, &1_u32.to_ne_bytes()), raw(UNKNOWN, &[])].concat();

    let request = RawRequest {
        family,
        command: <EchoRequest as Request>::COMMAND,
        version: Hush::VERSION,
        flags: REQUEST,
        attributes: &attributes,
    };

    let mut replies = genl.raw(&request).await?;

    replies.next().await.map(|_| "an answer\n".to_owned())
}

async fn large() -> Result<String, Error> {
    let mut genl = connect();
    let mut hush = HushClient::new(&mut genl);

    let blob = hush
        .blob(&BlobRequest {
            id: 2,
            size: 32_000,
        })
        .await
        .map(|x| data("blob", x.id, x.data))?;

    let bulk = hush
        .bulk(&BulkRequest {
            id: 3,
            size: 60_000,
        })
        .await
        .map(|x| data("bulk", x.id, x.data))?;

    Ok(format!("{blob}{bulk}"))
}

async fn in_order(hush: &mut Hushed<'_>, first: u32, n: u32) -> Result<bool, Error> {
    for id in first..first + n {
        if hush.echo(&EchoRequest { id }).await?.id != id {
            return Ok(false);
        }
    }

    Ok(true)
}

async fn row() -> Result<String, Error> {
    let mut genl = connect();
    let ordered = in_order(&mut HushClient::new(&mut genl), 1, ROW).await?;
    let left = genl.into_transport().try_recv(&mut vec![]).await?;

    Ok(format!(
        "{ROW} echoes, in order: {ordered}\nleft over: {}\n",
        if left { "a message" } else { "none" }
    ))
}

fn caller(first: u32) -> bool {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime")
        .block_on(async {
            let mut genl = connect();

            in_order(&mut HushClient::new(&mut genl), first, EACH)
                .await
                .unwrap_or(false)
        })
}

fn parallel() -> String {
    let ordered = thread::scope(|s| {
        let callers: Vec<_> = (0..CALLERS)
            .map(|i| s.spawn(move || caller(1 + i * EACH)))
            .collect();

        callers
            .into_iter()
            .all(|x| x.join().expect("a caller that did not panic"))
    });

    format!("{CALLERS} callers of {EACH} echoes, each in order: {ordered}\n")
}

async fn dumps() -> Result<String, Error> {
    let mut genl = connect();
    let mut hush = HushClient::new(&mut genl);
    let mut xs = hush.list_dump().await?;
    let mut ids = vec![];

    while let Some(x) = xs.next().await? {
        ids.push(x.id);
    }

    let n = u32::try_from(ids.len()).expect("a count of ids");
    let ordered = ids.iter().copied().eq(1..=n);
    let after = echoed(&mut hush, "echo", 4).await?;
    let mut xs = hush.list_dump().await?;
    let early = xs.next().await?.map_or(0, |_| 1);

    let last = echoed(&mut hush, "echo", 5).await?;

    Ok(format!(
        "dump: {n} ids, in order: {ordered}\n{after}left early: {early} id\n{last}"
    ))
}

async fn twice() -> Result<String, Error> {
    let mut genl = connect();
    let mut hush = HushClient::new(&mut genl);
    let first = hush.twice(&TwiceRequest { id: 7 }).await?.id;
    let next = echoed(&mut hush, "next", 8).await?;
    let then = echoed(&mut hush, "then", 9).await?;

    Ok(format!("twice: id {first}\n{next}{then}"))
}

async fn rust(case: Case) -> String {
    rendered(match case {
        Case::Missing => missing().await,
        Case::Flags => flags().await,
        Case::ShowOdd => shown(3).await,
        Case::ShowEven => shown(4).await,
        Case::Fails => shown(9).await,
        Case::OutOfRange => shown(20_000).await,
        Case::Unknown => unknown().await,
        Case::Sample => HushClient::new(&mut connect())
            .sample()
            .await
            .map(|x| sample(&x)),
        Case::Large => large().await,
        Case::Row => row().await,
        Case::Parallel => Ok(parallel()),
        Case::Dumps => dumps().await,
        Case::Twice => twice().await,
    })
}

#[test_case(Case::Missing, "mute: no reply\necho: id 6\nsame socket: yes\n" ; "a do with no answer is no reply and the socket serves the next do")]
#[test_case(Case::Flags, "echo: flags 0x1\nmark: acknowledged\necho: flags 0x1, mark flags 0x5\n" ; "a do with a reply carries no ack flag and a do with none carries it")]
#[test_case(Case::ShowOdd, "id 3, note odd, peer 10.0.0.1, tags [3, 4], peers [10.0.0.1, 10.0.0.2], hosts [10.0.0.9]\n" ; "a reply has each form of a field")]
#[test_case(Case::ShowEven, "id 4, note none, peer none, tags [4, 5], peers [10.0.0.1, 10.0.0.2], hosts [10.0.0.9]\n" ; "a reply leaves out its optional fields")]
#[test_case(Case::Fails, "errno 2: the handler refuses this id\n" ; "a handler error is the answer")]
#[test_case(Case::OutOfRange, "errno 34: integer out of range\n" ; "a value out of range is refused by the policy")]
#[test_case(Case::Sample, "small 200, half 60000, word 4000000000, size 1099511627776, delta -8, shift -16000, offset -2000000000, balance -1099511627776, count 8589934592, change -9, live true, port 8080, addr 192.168.1.2, label every kind, blob [1, 2, 3]\n" ; "a reply has each scalar type")]
#[test_case(Case::Large, "blob: id 2, 32000 bytes, in order: true\nbulk: id 3, 60000 bytes, in order: true\n" ; "a reply near the buffer and one above it")]
#[test_case(Case::Row, "1000 echoes, in order: true\nleft over: none\n" ; "many dos in a row leave no message")]
#[test_case(Case::Parallel, "8 callers of 100 echoes, each in order: true\n" ; "callers in parallel each get their replies")]
#[test_case(Case::Dumps, "dump: 3000 ids, in order: true\necho: id 4\nleft early: 1 id\necho: id 5\n" ; "a do after a dump and after a dump left early")]
#[test_case(Case::Twice, "twice: id 7\nnext: refused\nthen: id 9\n" ; "a second reply to a do is refused at the next do and the do after it runs")]
#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_do_without_the_ack(case: Case, expected: &str) {
    assert_eq!(rust(case).await, expected);
}

#[tokio::test]
#[ignore = "needs the tally module loaded; CI loads it in the Kernel Module job"]
async fn a_do_without_the_ack_refuses_an_unknown_attribute() {
    assert_eq!(
        rust(Case::Unknown).await,
        format!(
            "errno 22: {}\n",
            by_table("unknown attribute", "Unknown attribute type")
        )
    );
}

#[test_case(Case::Missing, "missing")]
#[test_case(Case::Flags, "flags")]
#[test_case(Case::ShowOdd, "show-odd")]
#[test_case(Case::ShowEven, "show-even")]
#[test_case(Case::Fails, "fails")]
#[test_case(Case::OutOfRange, "out-of-range")]
#[test_case(Case::Unknown, "unknown")]
#[test_case(Case::Sample, "sample")]
#[test_case(Case::Large, "large")]
#[test_case(Case::Row, "row")]
#[test_case(Case::Parallel, "parallel")]
#[test_case(Case::Dumps, "dumps")]
#[test_case(Case::Twice, "twice")]
#[tokio::test]
#[ignore = "needs the tally module loaded and libnl3; CI loads it in the Kernel Module job"]
async fn the_c_client_reads_what_the_rust_client_reads_without_the_ack(case: Case, name: &str) {
    assert_eq!(driver("hush", name), rust(case).await);
}
