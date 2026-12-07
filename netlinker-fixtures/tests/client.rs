use netlinker::{Client, Error, Place, Replay, Sent};
use netlinker_fixtures::{
    device, encoded,
    strict::{GadgetClient, Get, GetDoRequest, GetDumpRequest, PeerDump, SetRequest},
};
use proptest::{collection::vec, prelude::*, sample::Index};

const GADGET: u16 = 0x20;
const REQUEST: u16 = 0x1;
const ACK: u16 = 0x4;
const ENODEV: i32 = 19;
const ENOENT: i32 = 2;
const EPERM: i32 = 1;

fn kernel(f: impl FnOnce(&mut Replay) -> Result<&mut Replay, Error>) -> Client<Replay> {
    let mut x = Replay::default();

    f(x.family(GADGET)).expect("a script of records that encode");

    Client::new(x)
}

#[tokio::test]
async fn a_do_gets_its_typed_reply() {
    let mut genl = kernel(|x| x.reply(&device()));
    let mut gadget = GadgetClient::new(&mut genl);

    assert_eq!(gadget.get(&GetDoRequest { id: 7 }).await, Ok(device()));
}

#[tokio::test]
async fn a_dump_gives_each_typed_record() {
    let one = Get { id: 8, ..device() };
    let mut genl = kernel(|x| x.dump(&[&[device()], &[one]]));
    let mut gadget = GadgetClient::new(&mut genl);

    let mut xs = gadget
        .get_dump(&GetDumpRequest { name: "eth0" })
        .await
        .unwrap();

    let mut ids = vec![];

    while let Some(x) = xs.next().await.unwrap() {
        ids.push((x.id, x.name.to_owned()));
    }

    assert_eq!(ids, [(7, "eth0".to_owned()), (8, "eth0".to_owned())]);
}

#[tokio::test]
async fn a_dump_with_no_request_fields_takes_no_argument() {
    let mut genl = kernel(|x| x.dump(&[&[PeerDump { peer: "up" }]]));
    let mut gadget = GadgetClient::new(&mut genl);
    let mut xs = gadget.peer_dump().await.unwrap();

    assert_eq!(xs.next().await, Ok(Some(PeerDump { peer: "up" })));
}

#[tokio::test]
async fn a_set_gets_its_ack() {
    let mut genl = kernel(|x| Ok(x.ack()));
    let mut gadget = GadgetClient::new(&mut genl);

    assert_eq!(gadget.set(&SetRequest::from(&device())).await, Ok(()));
}

#[tokio::test]
async fn a_set_sends_its_command_and_its_fields() {
    let set = SetRequest::from(&device());
    let mut genl = kernel(|x| Ok(x.ack()));

    GadgetClient::new(&mut genl).set(&set).await.unwrap();

    assert_eq!(
        genl.transport().requests().last(),
        Some(&Sent {
            family: GADGET,
            flags: REQUEST | ACK,
            command: 4,
            payload: encoded(&set),
        })
    );
}

#[tokio::test]
async fn a_kernel_error_reaches_the_caller() {
    let mut genl = kernel(|x| Ok(x.error(ENODEV, Some("no such device"))));
    let mut gadget = GadgetClient::new(&mut genl);

    assert_eq!(
        gadget.get(&GetDoRequest { id: 99 }).await,
        Err(Error::Kernel {
            errno: ENODEV,
            message: Some("no such device".to_owned()),
            place: Place::ErrorMessage,
        })
    );
}

fn lookup(errno: i32) -> Client<Replay> {
    let mut x = Replay::default();

    x.error(errno, None);

    Client::new(x)
}

#[tokio::test]
async fn a_do_to_a_family_that_the_kernel_lacks_is_no_family() {
    let mut genl = lookup(ENOENT);

    assert_eq!(
        GadgetClient::new(&mut genl)
            .get(&GetDoRequest { id: 7 })
            .await,
        Err(Error::NoFamily { name: "gadget" })
    );
}

#[tokio::test]
async fn a_dump_of_a_family_that_the_kernel_lacks_is_no_family() {
    let mut genl = lookup(ENOENT);

    assert_eq!(
        GadgetClient::new(&mut genl)
            .get_dump(&GetDumpRequest { name: "eth0" })
            .await
            .map(|_| ()),
        Err(Error::NoFamily { name: "gadget" })
    );
}

#[tokio::test]
async fn an_operation_that_the_kernel_answers_with_enoent_is_a_kernel_error() {
    let mut genl = kernel(|x| Ok(x.error(ENOENT, None)));

    assert_eq!(
        GadgetClient::new(&mut genl)
            .get(&GetDoRequest { id: 99 })
            .await,
        Err(Error::Kernel {
            errno: ENOENT,
            message: None,
            place: Place::ErrorMessage,
        })
    );
}

#[tokio::test]
async fn a_lookup_that_the_kernel_refuses_for_another_reason_is_a_kernel_error() {
    let mut genl = lookup(EPERM);

    assert_eq!(
        GadgetClient::new(&mut genl)
            .get(&GetDoRequest { id: 7 })
            .await,
        Err(Error::Kernel {
            errno: EPERM,
            message: None,
            place: Place::ErrorMessage,
        })
    );
}

#[tokio::test]
async fn a_family_that_was_missing_is_looked_up_again() {
    let mut x = Replay::default();

    x.error(ENOENT, None)
        .family(GADGET)
        .reply(&device())
        .expect("a record that encodes");

    let mut genl = Client::new(x);
    let mut gadget = GadgetClient::new(&mut genl);
    let request = GetDoRequest { id: 7 };

    let first = gadget.get(&request).await.map(|_| ());
    let second = gadget.get(&request).await;

    assert_eq!(
        (first, second),
        (Err(Error::NoFamily { name: "gadget" }), Ok(device()))
    );
}

async fn ids(parts: &[&[Get<'_>]]) -> Result<Vec<u32>, Error> {
    let mut genl = kernel(|x| x.dump(parts));
    let mut gadget = GadgetClient::new(&mut genl);
    let mut xs = gadget.get_dump(&GetDumpRequest { name: "eth0" }).await?;
    let mut ids = vec![];

    while let Some(x) = xs.next().await? {
        ids.push(x.id);
    }

    Ok(ids)
}

proptest! {
    #[test]
    fn each_split_of_a_dump_over_datagrams_gives_the_same_records(
        xs in vec(any::<u32>(), 0..12),
        cuts in vec(any::<Index>(), 0..4),
    ) {
        let records: Vec<_> = xs.iter().map(|&id| Get { id, ..device() }).collect();
        let mut at: Vec<_> = cuts.iter().map(|x| x.index(records.len() + 1)).collect();

        at.push(0);
        at.push(records.len());
        at.sort_unstable();

        let parts: Vec<_> = at.windows(2).filter_map(|x| records.get(*x.first()?..*x.last()?)).collect();

        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();

        prop_assert_eq!(runtime.block_on(ids(&parts)), Ok(xs));
    }
}
