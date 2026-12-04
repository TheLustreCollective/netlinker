use netlinker::{Attrs, Decode, Encode, Family, Request, put};
use netlinker_examples::thermostat::{
    Mode, Reading, Thermostat, Zone, ZoneDoRequest, ZoneDumpRequest, ZoneSetRequest,
};
use std::error::Error;

const ZONE_MODE: u16 = 3;

fn main() -> Result<(), Box<dyn Error>> {
    println!(
        "Family `{}`, version {}",
        Thermostat::NAME,
        Thermostat::VERSION
    );

    println!("\n1. Encode requests");

    println!("{}", request("zone-get do", &ZoneDoRequest { id: 1 })?);
    println!("{}", request("zone-get dump", &ZoneDumpRequest)?);

    let heat = ZoneSetRequest {
        id: 1,
        mode: Mode::Heat,
        target: Some(215),
    };

    println!("{}", request("zone-set heat to 21.5 C", &heat)?);

    let standby = ZoneSetRequest {
        id: 1,
        mode: Mode::Standby,
        target: None,
    };

    println!("{}", request("zone-set standby", &standby)?);

    let living = Zone {
        id: 1,
        name: "living room",
        mode: Mode::Heat,
        target: 215,
        sensor: Reading {
            temperature: 198,
            humidity: 41,
        },
        alert: vec![],
    };

    let payload = encoded(&living)?;

    println!(
        "\n2. Decode the reply to the zone-get do request, as the kernel writes it{}",
        hex(&payload)
    );

    println!("{:#?}", Zone::decode(&payload)?);

    println!("\n3. Decode a dump: one message for each zone");

    let kitchen = Zone {
        id: 2,
        name: "kitchen",
        mode: Mode::Auto,
        target: 200,
        sensor: Reading {
            temperature: 211,
            humidity: 55,
        },
        alert: vec![],
    };

    let cellar = Zone {
        id: 3,
        name: "cellar",
        mode: Mode::Standby,
        target: 120,
        sensor: Reading {
            temperature: 93,
            humidity: 78,
        },
        alert: vec!["damp", "cold"],
    };

    for zone in [&living, &kitchen, &cellar] {
        let payload = encoded(zone)?;
        let x = Zone::decode(&payload)?;

        println!(
            "zone {} {:?}: {:?}, target {:.1} C, now {:.1} C at {}% humidity, alerts {:?}",
            x.id,
            x.name,
            x.mode,
            f64::from(x.target) / 10.0,
            f64::from(x.sensor.temperature) / 10.0,
            x.sensor.humidity,
            x.alert
        );
    }

    println!("\n4. A reply that does not agree with the spec is an error");

    let mut extra = encoded(&living)?;

    put(&mut extra, 9, &[1])?;

    let garage = with_mode(&payload, 7)?;

    for (what, payload) in [
        ("one attribute more", extra),
        ("a mode that the enum does not have", garage),
    ] {
        match Zone::decode(&payload) {
            Ok(x) => return Err(format!("{what} was accepted: {x:?}").into()),
            Err(e) => println!("{what}: {e}"),
        }
    }

    Ok(())
}

fn encoded(x: &impl Encode) -> Result<Vec<u8>, netlinker::Error> {
    let mut buf = vec![];

    x.encode(&mut buf)?;

    Ok(buf)
}

fn with_mode(payload: &[u8], mode: u8) -> Result<Vec<u8>, netlinker::Error> {
    let mut buf = vec![];

    for x in Attrs::new("zone", payload) {
        let x = x?;

        let bytes = match x.kind() {
            ZONE_MODE => &[mode][..],
            _ => x.bytes(),
        };

        put(&mut buf, x.kind(), bytes).map_err(|e| e.at("zone", "any"))?;
    }

    Ok(buf)
}

fn request<R: Request>(operation: &str, x: &R) -> Result<String, netlinker::Error> {
    let payload = encoded(x)?;

    Ok(format!(
        "{operation}: command {} of `{}`, {} bytes{}",
        R::COMMAND,
        R::Family::NAME,
        payload.len(),
        hex(&payload)
    ))
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .enumerate()
        .map(|(i, byte)| {
            let gap = match i % 16 {
                0 => "\n    ",
                4 | 8 | 12 => " ",
                _ => "",
            };

            format!("{gap}{byte:02x}")
        })
        .collect()
}
