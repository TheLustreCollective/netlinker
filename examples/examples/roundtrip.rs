use netlinker::{Decode, Family, Fault, Nest, Request, put, put_str};
use netlinker_examples::thermostat::{
    Mode, Thermostat, Zone, ZoneDoRequest, ZoneDumpRequest, ZoneSetRequest,
};
use std::error::Error;

// The generator exports no attribute ids: these are those of `specs/thermostat.yaml`, in order.
const ZONE_ID: u16 = 1;
const ZONE_NAME: u16 = 2;
const ZONE_MODE: u16 = 3;
const ZONE_TARGET: u16 = 4;
const ZONE_SENSOR: u16 = 5;
const ZONE_ALERT: u16 = 6;
const READING_TEMPERATURE: u16 = 1;
const READING_HUMIDITY: u16 = 2;

struct KernelReply {
    id: u32,
    name: &'static str,
    mode: u8,
    target: u32,
    temperature: i32,
    humidity: u8,
    alerts: &'static [&'static str],
}

impl KernelReply {
    fn payload(&self) -> Result<Vec<u8>, Fault> {
        let mut buf = vec![];

        put(&mut buf, ZONE_ID, &self.id.to_ne_bytes())?;
        put_str(&mut buf, ZONE_NAME, self.name)?;
        put(&mut buf, ZONE_MODE, &[self.mode])?;
        put(&mut buf, ZONE_TARGET, &self.target.to_ne_bytes())?;

        let sensor = Nest::begin(&mut buf, ZONE_SENSOR);

        put(
            &mut buf,
            READING_TEMPERATURE,
            &self.temperature.to_ne_bytes(),
        )?;

        put(&mut buf, READING_HUMIDITY, &[self.humidity])?;

        sensor.end(&mut buf)?;

        for x in self.alerts {
            put_str(&mut buf, ZONE_ALERT, x)?;
        }

        Ok(buf)
    }
}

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

    let living = KernelReply {
        id: 1,
        name: "living room",
        mode: Mode::Heat.into(),
        target: 215,
        temperature: 198,
        humidity: 41,
        alerts: &[],
    };

    let payload = living.payload()?;

    println!(
        "\n2. Decode the reply to the zone-get do request, as the kernel writes it{}",
        hex(&payload)
    );

    println!("{:#?}", Zone::decode(&payload)?);

    println!("\n3. Decode a dump: one message for each zone");

    let kitchen = KernelReply {
        id: 2,
        name: "kitchen",
        mode: Mode::Auto.into(),
        target: 200,
        temperature: 211,
        humidity: 55,
        ..living
    };

    let cellar = KernelReply {
        id: 3,
        name: "cellar",
        mode: Mode::Standby.into(),
        target: 120,
        temperature: 93,
        humidity: 78,
        alerts: &["damp", "cold"],
    };

    for zone in [&living, &kitchen, &cellar] {
        let payload = zone.payload()?;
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

    let mut extra = living.payload()?;

    put(&mut extra, 9, &[1])?;

    let garage = KernelReply { mode: 7, ..living }.payload()?;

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

fn request<R: Request>(operation: &str, x: &R) -> Result<String, netlinker::Error> {
    let mut payload = vec![];

    x.encode(&mut payload)?;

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
