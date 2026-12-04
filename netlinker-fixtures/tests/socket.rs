#![cfg(target_os = "linux")]

use netlinker::{Client, Error, Socket};
use netlinker_fixtures::{
    beacon::{BeaconClient, FlashRequest},
    datagram::{ERROR, message},
    nlctrl::{GetfamilyDoRequest, NlctrlClient},
};

const NLCTRL: u16 = 0x10;
const ENOENT: i32 = 2;

fn socket() -> Client<Socket> {
    Client::connect().expect("a generic netlink socket")
}

async fn id(genl: &mut Client<Socket>, name: &str) -> Result<u16, Error> {
    NlctrlClient::new(genl)
        .getfamily(&GetfamilyDoRequest { family_name: name })
        .await
        .map(|x| x.family_id)
}

#[tokio::test]
async fn a_do_gets_the_id_of_nlctrl() {
    assert_eq!(id(&mut socket(), "nlctrl").await, Ok(NLCTRL));
}

#[tokio::test]
async fn each_socket_gets_its_own_port() {
    assert_ne!(socket().transport().port(), socket().transport().port());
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
async fn a_do_for_a_name_that_no_family_has_is_a_kernel_error() {
    assert_eq!(
        id(&mut socket(), "no-such-family").await,
        Err(Error::Kernel {
            errno: ENOENT,
            message: None,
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
        Err(Error::Kernel {
            errno: ENOENT,
            message: None,
        })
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
