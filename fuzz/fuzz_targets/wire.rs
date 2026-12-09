//! Holds: arbitrary datagrams through each public reply path end, never panic,
//! and never make an allocation sized by a length field.
#![no_main]

use libfuzzer_sys::fuzz_target;
use netlinker::{Client, RawReply, RawRequest};
use netlinker_fixtures::strict::GetDumpRequest;
use netlinker_fuzz::{Script, block_on, bounded, walk};

const FAMILY: u16 = 0x20;
const DEPTH: usize = 4;
const GROWTH: usize = 4;
const STEPS: u32 = 4;
const STEP_BITS: u32 = 2;
const STEP_MASK: u8 = 0b11;

enum Step {
    Family,
    Call,
    Dump,
    Typed,
}

fn steps(plan: u8) -> impl Iterator<Item = Step> {
    (0..STEPS).map(move |i| match (plan >> (STEP_BITS * i)) & STEP_MASK {
        0 => Step::Family,
        1 => Step::Call,
        2 => Step::Dump,
        _ => Step::Typed,
    })
}

async fn raw(client: &mut Client<Script<'_>>, request: RawRequest<'_>) {
    let Ok(mut replies) = client.raw(&request).await else {
        return;
    };

    while let Ok(Some(x)) = replies.next().await {
        if let RawReply::Message { attributes, .. } = x {
            walk("fuzz", attributes, DEPTH);
        }
    }
}

async fn typed(client: &mut Client<Script<'_>>) {
    let Ok(mut replies) = client.dump(&GetDumpRequest { name: "" }).await else {
        return;
    };

    while let Ok(Some(_)) = replies.next().await {}
}

fn exchange(plan: u8, script: Script<'_>) {
    let mut client = Client::new(script);

    steps(plan).for_each(|step| {
        let done = block_on(async {
            match step {
                Step::Family => _ = client.family_id("gadget").await,
                Step::Call => raw(&mut client, RawRequest::call(FAMILY, 1, 2, &[])).await,
                Step::Dump => raw(&mut client, RawRequest::dump(FAMILY, 1, 2, &[])).await,
                Step::Typed => typed(&mut client).await,
            }
        });

        assert!(
            done.is_ready(),
            "a future waits on a transport that never waits"
        );
    });
}

fuzz_target!(|data: &[u8]| {
    let Some((plan, input)) = data.split_first() else {
        return;
    };

    let script = Script::new(input);

    bounded(data.len(), GROWTH, || exchange(*plan, script));
});
