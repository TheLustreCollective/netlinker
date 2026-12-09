mod libnl3;

use crate::libnl3::run;
use netlinker::Client;
use netlinker_fixtures::{
    batch::{BatchClient, GetRequest, Inner, PutRequest},
    datagram::{CTRL, ERROR, Wire, generic, message},
    raw,
};

const BATCH: u16 = 32;
const FAMILY_ID: u16 = 1;
const ID: u16 = 2;
const HEADER: usize = 16;

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("target-{i:013}")).collect()
}

fn c_request(case: &str) -> String {
    run(
        &format!("same-{case}"),
        &[("batch", include_str!("request.yaml"))],
        &[("main.c", include_str!("drivers/request.c").to_owned())],
        &[case],
    )
    .lines()
    .last()
    .expect("the bytes of the request")
    .to_owned()
}

fn hex(mut x: Vec<u8>) -> String {
    x.get_mut(8..HEADER).expect("a netlink header").fill(0);

    x.iter().map(|b| format!("{b:02x}")).collect()
}

fn ack(seq: u32) -> Vec<u8> {
    message(ERROR, 0, seq, &[0; 4 + HEADER])
}

async fn rust_requests() -> Vec<String> {
    let get = names(3);
    let put = names(2);

    let wire = Wire {
        incoming: [
            generic(CTRL, 0, 1, &raw(FAMILY_ID, &BATCH.to_ne_bytes())),
            generic(BATCH, 0, 2, &raw(ID, &7_u32.to_ne_bytes())),
            ack(3),
        ]
        .into(),
        sent: vec![],
    };

    let mut client = Client::new(wire);
    let mut batch = BatchClient::new(&mut client);

    batch
        .get(&GetRequest {
            name: get.iter().map(String::as_str).collect(),
        })
        .await
        .expect("the reply of the get");

    batch
        .put(&PutRequest {
            name: put.iter().map(String::as_str).collect(),
            id: 4,
            port: 443,
            addr: 0x7f00_0001,
            flag: true,
            label: "a label",
            blob: &[1, 2, 3, 4, 5],
            inner: Inner { id: 6 },
            tags: vec![7, 8, 9],
            inners: vec![Inner { id: 1 }, Inner { id: 2 }],
        })
        .await
        .expect("the ack of the put");

    client
        .into_transport()
        .sent
        .into_iter()
        .skip(1)
        .map(hex)
        .collect()
}

#[tokio::test]
#[ignore = "needs Linux and libnl3; CI runs it in the libnl3 job"]
async fn the_c_and_the_rust_client_send_the_same_bytes_for_a_do_with_and_without_a_reply() {
    assert_eq!(
        rust_requests().await,
        [c_request("small"), c_request("put-each")]
    );
}
