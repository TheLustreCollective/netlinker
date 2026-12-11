use netlinker::{Client, Record, Replay};
use netlinker_build::{spec::Spec, text};
use netlinker_examples::thermostat::{Mode, Reading, ThermostatClient, Zone, ZoneDoRequest};
use std::error::Error;

const THERMOSTAT: u16 = 0x1c;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let zone = Zone {
        id: 1,
        name: "living room",
        mode: Mode::Heat,
        target: 200,
        sensor: Reading {
            temperature: 195,
            humidity: 40,
        },
        alert: vec![],
    };

    let mut kernel = Replay::default();

    kernel.family(THERMOSTAT).reply(&zone)?;

    let mut genl = Client::new(Record::start(kernel, vec![]).await?);

    ThermostatClient::new(&mut genl)
        .zone_get(&ZoneDoRequest { id: 1 })
        .await?;

    let (_, capture) = genl.into_transport().finish().await?;

    let specs: [Spec; 2] = [
        include_str!("../specs/thermostat.yaml").parse()?,
        include_str!("../specs/nlctrl.yaml").parse()?,
    ];

    let text = text::to_text(&capture, &specs)?;

    print!("{text}");

    let mut genl = Client::new(Replay::from_capture(text::to_capture(&text, &specs)?)?);

    let mut thermostat = ThermostatClient::new(&mut genl);

    let zone = thermostat.zone_get(&ZoneDoRequest { id: 1 }).await?;

    println!("replayed from the text: zone 1 is {:?}", zone.name);

    Ok(())
}
