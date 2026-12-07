use netlinker::{Client, Error, Replay};
use netlinker_examples::thermostat::{
    Mode, Reading, ThermostatClient, Zone, ZoneDoRequest, ZoneSetRequest,
};

const THERMOSTAT: u16 = 0x1c;
const ENOENT: i32 = 2;

fn kernel() -> Result<Replay, Error> {
    let living = Zone {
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

    let kitchen = Zone {
        id: 2,
        name: "kitchen",
        mode: Mode::Auto,
        ..living.clone()
    };

    let cellar = Zone {
        id: 3,
        name: "cellar",
        mode: Mode::Standby,
        alert: vec!["damp", "cold"],
        ..living.clone()
    };

    let mut x = Replay::default();

    x.family(THERMOSTAT)
        .reply(&living)?
        .dump(&[&[living, kitchen], &[cellar]])?
        .ack()
        .error(ENOENT, Some("no such zone"));

    Ok(x)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let mut genl = Client::new(kernel()?);
    let mut thermostat = ThermostatClient::new(&mut genl);

    let zone = thermostat.zone_get(&ZoneDoRequest { id: 1 }).await?;

    println!(
        "zone {} {:?} is in {:?} mode",
        zone.id, zone.name, zone.mode
    );

    let mut zones = thermostat.zone_get_dump().await?;

    while let Some(zone) = zones.next().await? {
        println!("zone {} {:?}: alerts {:?}", zone.id, zone.name, zone.alert);
    }

    let heat = ZoneSetRequest {
        id: 1,
        mode: Mode::Heat,
        target: Some(215),
    };

    thermostat.zone_set(&heat).await?;

    println!("zone 1 is set to heat to 21.5 C");

    let missing = ZoneSetRequest {
        id: 99,
        mode: Mode::Standby,
        target: None,
    };

    match thermostat.zone_set(&missing).await {
        Err(Error::Kernel { errno, message, .. }) => {
            println!("zone 99: errno {errno}, {message:?}")
        }
        other => other?,
    }

    Ok(())
}
