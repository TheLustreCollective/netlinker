#![cfg(target_os = "linux")]

use netlinker::{Client, Error, Place, Port, Socket, SocketOptions, Transport};
use netlinker_fixtures::{
    beacon::{BeaconClient, FlashRequest},
    datagram::{DONE, DUMP, ERROR, REQUEST, message},
    nlctrl::{GetfamilyDoRequest, NlctrlClient},
    raw,
};

const NLCTRL: u16 = 0x10;
const ENOENT: i32 = 2;
const RECEIVE_BUFFER: usize = 65_536;
const FIXED: u32 = 0x4000_0001;
const GETPOLICY: u8 = 10;
const FAMILY_ID: u16 = 1;
const HEADER: usize = 16;
const PAGE_DATAGRAM: usize = 8192;
const THREE_DATAGRAMS: usize = 12_288;

fn socket() -> Client<Socket> {
    Client::connect().expect("a generic netlink socket")
}

fn rmem(name: &str) -> usize {
    std::fs::read_to_string(format!("/proc/sys/net/core/rmem_{name}"))
        .expect("a readable sysctl")
        .trim()
        .parse()
        .expect("a number of bytes")
}

fn receive_buffer(bytes: usize) -> Result<usize, Error> {
    Client::connect_with(SocketOptions::default().receive_buffer(bytes))?
        .transport()
        .receive_buffer()
}

async fn id(genl: &mut Client<Socket>, name: &str) -> Result<u16, Error> {
    NlctrlClient::new(genl)
        .getfamily(&GetfamilyDoRequest { family_name: name })
        .await
        .map(|x| x.family_id)
}

async fn families() -> Vec<u16> {
    let mut genl = socket();
    let mut nlctrl = NlctrlClient::new(&mut genl);
    let mut xs = nlctrl.getfamily_dump().await.expect("a family dump");
    let mut ids = vec![];

    while let Some(x) = xs.next().await.expect("a family") {
        ids.push(x.family_id);
    }

    ids
}

fn last_kind(datagram: &[u8]) -> u16 {
    let mut rest = datagram;
    let mut kind = 0;

    while let [l0, l1, l2, l3, k0, k1, ..] = *rest {
        let len = usize::try_from(u32::from_ne_bytes([l0, l1, l2, l3])).expect("a length");

        kind = u16::from_ne_bytes([k0, k1]);
        rest = rest
            .split_at(len.next_multiple_of(4).max(HEADER).min(rest.len()))
            .1;
    }

    kind
}

async fn policy(socket: &mut Socket, seq: u32, family: u16) -> Vec<usize> {
    let body = [
        &[GETPOLICY, 1, 0, 0][..],
        &raw(FAMILY_ID, &family.to_ne_bytes()),
    ]
    .concat();
    let mut buf = vec![];
    let mut sizes = vec![];

    socket
        .send(&message(NLCTRL, REQUEST | DUMP, seq, &body))
        .await
        .expect("a sent policy dump request");

    while ![DONE, ERROR].contains(&last_kind(&buf)) {
        socket
            .recv(&mut buf)
            .await
            .expect("a datagram of the policy dump");

        sizes.push(buf.len());
    }

    sizes
}

#[tokio::test]
async fn a_do_gets_the_id_of_nlctrl() {
    assert_eq!(id(&mut socket(), "nlctrl").await, Ok(NLCTRL));
}

#[tokio::test]
async fn a_datagram_above_the_read_buffer_is_truncated() {
    let mut genl = Client::connect_with(SocketOptions::default().read_buffer(HEADER))
        .expect("a generic netlink socket");

    assert!(matches!(
        id(&mut genl, "nlctrl").await,
        Err(Error::Truncated {
            set: "netlink datagram",
            have: HEADER,
            ..
        })
    ));
}

#[tokio::test]
async fn each_socket_gets_its_own_port() {
    assert_ne!(socket().transport().port(), socket().transport().port());
}

fn fixed(port: u32) -> Result<Client<Socket>, Error> {
    Client::connect_with(SocketOptions::default().port(Port::Fixed(port)))
}

#[tokio::test]
async fn a_socket_gets_the_fixed_port_that_it_asks_for() {
    assert_eq!(fixed(FIXED).map(|x| x.transport().port()), Ok(FIXED));
}

#[tokio::test]
async fn a_fixed_port_that_another_socket_holds_is_an_error() {
    let _held = fixed(FIXED + 1).expect("a socket on a free port");

    assert_eq!(
        fixed(FIXED + 1).err(),
        Some(Error::PortInUse { port: FIXED + 1 })
    );
}

#[tokio::test]
async fn a_socket_with_no_request_has_the_default_receive_buffer() {
    assert_eq!(socket().transport().receive_buffer(), Ok(rmem("default")));
}

#[tokio::test]
async fn the_kernel_reports_twice_the_receive_buffer_that_was_asked() {
    assert_eq!(receive_buffer(RECEIVE_BUFFER), Ok(2 * RECEIVE_BUFFER));
}

#[tokio::test]
async fn a_receive_buffer_that_does_not_fit_in_a_c_int_is_an_error() {
    assert!(matches!(
        receive_buffer(usize::MAX),
        Err(Error::Transport {
            kind: std::io::ErrorKind::InvalidInput,
            ..
        })
    ));
}

#[tokio::test]
#[ignore = "needs CAP_NET_ADMIN to pass rmem_max; CI runs it under sudo"]
async fn a_privileged_socket_gets_a_receive_buffer_above_rmem_max() {
    let bytes = 2 * rmem("max");

    assert_eq!(receive_buffer(bytes), Ok(2 * bytes));
}

#[tokio::test]
async fn a_dump_lists_nlctrl() {
    let mut genl = socket();
    let mut nlctrl = NlctrlClient::new(&mut genl);
    let mut xs = nlctrl.getfamily_dump().await.unwrap();
    let mut names = vec![];

    while let Some(x) = xs.next().await.unwrap() {
        names.push(x.family_name.to_owned());
    }

    assert!(names.iter().any(|x| x == "nlctrl"), "{names:?}");
}

#[tokio::test]
async fn a_large_dump_comes_in_datagrams_larger_than_a_page() {
    let mut socket = socket().into_transport();
    let mut dumps = vec![];

    for (seq, family) in (1..).zip(families().await) {
        dumps.push(policy(&mut socket, seq, family).await);
    }

    let largest = dumps
        .iter()
        .filter(|x| x.iter().sum::<usize>() > THREE_DATAGRAMS)
        .flatten()
        .max()
        .expect("a family whose policy dump is large enough to pass its third datagram");

    assert!(*largest > PAGE_DATAGRAM, "{dumps:?}");
}

#[tokio::test]
async fn a_do_for_a_name_that_no_family_has_is_a_kernel_error() {
    assert_eq!(
        id(&mut socket(), "no-such-family").await,
        Err(Error::Kernel {
            errno: ENOENT,
            message: None,
            place: Place::ErrorMessage,
        })
    );
}

#[tokio::test]
async fn a_request_to_a_family_that_the_kernel_lacks_fails_its_lookup() {
    let mut genl = socket();

    assert_eq!(
        BeaconClient::new(&mut genl)
            .flash(&FlashRequest { id: 1 })
            .await,
        Err(Error::NoFamily { name: "beacon" })
    );
}

#[tokio::test]
async fn a_request_after_a_dump_left_half_way_gets_its_reply() {
    let mut genl = socket();
    let mut nlctrl = NlctrlClient::new(&mut genl);
    let mut xs = nlctrl.getfamily_dump().await.unwrap();

    xs.next().await.unwrap();

    assert_eq!(id(&mut genl, "nlctrl").await, Ok(NLCTRL));
}

#[tokio::test]
#[ignore = "needs CAP_NET_ADMIN to send to another socket; CI runs it under sudo"]
async fn a_reply_from_a_socket_that_is_not_the_kernel_is_dropped() {
    let mut genl = socket();
    let forger = netlink_sys::Socket::new(libc::NETLINK_GENERIC as isize).unwrap();
    let to = netlink_sys::SocketAddr::new(genl.transport().port(), 0);

    // An error for the first request of the client, the lookup of the family id.
    let forged = message(ERROR, 0, 1, &(-libc::EPERM).to_ne_bytes());

    forger
        .send_to(&forged, &to, 0)
        .expect("CAP_NET_ADMIN, to send to the socket of the client");

    assert_eq!(id(&mut genl, "nlctrl").await, Ok(NLCTRL));
}
