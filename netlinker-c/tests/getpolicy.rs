#![cfg(target_os = "linux")]

use insta::assert_snapshot;
use netlinker::{Attr, Attrs, Client, Error, RawReply, RawRequest, Socket, put};
use std::collections::BTreeMap;

const NLCTRL: u16 = 0x10;
const GETPOLICY: u8 = 10;
const FAMILY_ID: u16 = 1;
const POLICY: u16 = 8;
const OP_POLICY: u16 = 9;
const POLICY_DO: u16 = 1;
const POLICY_DUMP: u16 = 2;
const SCAN: u16 = 4;

// Linux before 7.3 (261e8a37ecba) puts a dump-only op under command 0; scan is the one dump-only op of ledger.
const fn command(x: u16) -> u16 {
    match x {
        0 => SCAN,
        x => x,
    }
}

#[derive(Default)]
struct Policies {
    ops: BTreeMap<u16, Vec<(&'static str, u32)>>,
    attrs: BTreeMap<u32, Vec<u16>>,
}

impl Policies {
    fn read(&mut self, x: &Attr<'_>) -> Result<(), Error> {
        match x.kind() {
            OP_POLICY => x.nested("op policy").try_for_each(|op| {
                let op = op?;

                op.nested("op").try_for_each(|x| {
                    let x = x?;

                    let kind = match x.kind() {
                        POLICY_DO => "do",
                        POLICY_DUMP => "dump",
                        _ => return Ok(()),
                    };

                    self.ops
                        .entry(command(op.kind()))
                        .or_default()
                        .push((kind, x.u32().map_err(|e| e.at("op", kind))?));

                    Ok(())
                })
            }),
            POLICY => x.nested("policy").try_for_each(|policy| {
                let policy = policy?;

                policy.nested("attributes").try_for_each(|x| {
                    self.attrs
                        .entry(u32::from(policy.kind()))
                        .or_default()
                        .push(x?.kind());

                    Ok(())
                })
            }),
            _ => Ok(()),
        }
    }

    fn render(&self, names: &[(u16, &str)]) -> String {
        self.ops
            .iter()
            .map(|(op, xs)| {
                let name = names.iter().find(|(x, _)| x == op).map_or("?", |(_, x)| x);

                let parts = xs
                    .iter()
                    .map(|(kind, x)| {
                        let mut ids = self.attrs.get(x).cloned().unwrap_or_default();

                        ids.sort_unstable();

                        format!("{kind} {ids:?}")
                    })
                    .collect::<Vec<_>>()
                    .join(", ");

                format!("{name}: {parts}\n")
            })
            .collect()
    }
}

async fn policies(family: &'static str) -> Result<Policies, Error> {
    let mut genl: Client<Socket> = Client::connect()?;
    let id = genl.family_id(family).await?;
    let mut attributes = vec![];

    put(&mut attributes, FAMILY_ID, &id.to_ne_bytes())
        .map_err(|e| e.at("ctrl-attrs", "family-id"))?;

    let mut replies = genl
        .raw(&RawRequest::dump(NLCTRL, GETPOLICY, 1, &attributes))
        .await?;

    let mut x = Policies::default();

    while let Some(reply) = replies.next().await? {
        if let RawReply::Message { attributes, .. } = reply {
            Attrs::new("ctrl-attrs", attributes).try_for_each(|a| x.read(&a?))?;
        }
    }

    Ok(x)
}

#[tokio::test]
#[ignore = "needs the ledger module of tests/split loaded; CI loads it in the Kernel Module job"]
async fn the_kernel_gives_each_request_of_the_split_table_its_own_policy() {
    let names = [(1, "get"), (3, "put"), (4, "scan"), (5, "flush")];

    assert_snapshot!(
        policies("ledger").await.expect("the policies of ledger").render(&names),
        @r"
    get: do [1, 3], dump [2]
    put: do [1, 4, 5]
    scan: dump [1, 2]
    flush: do []
    "
    );
}
