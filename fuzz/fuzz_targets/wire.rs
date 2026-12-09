//! Holds: arbitrary datagrams through each public reply path end, never panic,
//! and never make an allocation sized by a length field.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::{Client, RawReply, RawRequest};
use netlinker_fixtures::strict::GetDumpRequest;
use netlinker_fuzz::{Script, block_on, bounded, walk};

const FAMILY: u16 = 0x20;

async fn raw(client: &mut Client<Script<'_>>, request: RawRequest<'_>) {
    let Ok(mut replies) = client.raw(&request).await else {
        return;
    };

    while let Ok(Some(x)) = replies.next().await {
        if let RawReply::Message { attributes, .. } = x {
            walk("fuzz", attributes, 4);
        }
    }
}

async fn typed(client: &mut Client<Script<'_>>) {
    let Ok(mut replies) = client.dump(&GetDumpRequest { name: "" }).await else {
        return;
    };

    while let Ok(Some(_)) = replies.next().await {}
}

async fn exchange(plan: u8, script: Script<'_>) {
    let mut client = Client::new(script);

    for step in [plan, plan >> 2, plan >> 4, plan >> 6] {
        match step & 3 {
            0 => _ = client.family_id("gadget").await,
            1 => raw(&mut client, RawRequest::call(FAMILY, 1, 2, &[])).await,
            2 => raw(&mut client, RawRequest::dump(FAMILY, 1, 2, &[])).await,
            _ => typed(&mut client).await,
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((plan, input)) = data.split_first() else {
        return;
    };

    let script = Script::new(input);

    bounded(data.len(), 4, || block_on(exchange(*plan, script)));
});
