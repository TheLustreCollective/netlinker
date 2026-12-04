use netlinker::{Decode, Family, Fault, Nest, Request, put, put_str};
use netlinker_examples::thermostat::{
    Mode, Thermostat, Zone, ZoneDoRequest, ZoneDumpRequest, ZoneSetRequest,
};
use std::{
    error::Error,
    io::{StdoutLock, Write},
};

const ZONE_ID: u16 = 1;
const ZONE_NAME: u16 = 2;
const ZONE_MODE: u16 = 3;
const ZONE_TARGET: u16 = 4;
const ZONE_SENSOR: u16 = 5;
const ZONE_ALERT: u16 = 6;
const READING_TEMPERATURE: u16 = 1;
const READING_HUMIDITY: u16 = 2;

fn main() -> Result<(), Box<dyn Error>> {
    let mut out = std::io::stdout().lock();

    writeln!(
        out,
        "Family `{}`, version {}",
        Thermostat::NAME,
        Thermostat::VERSION
    )?;

    writeln!(out, "\n1. Encode requests")?;
    request(&mut out, &ZoneDoRequest { id: 1 })?;
    request(&mut out, &ZoneDumpRequest)?;
    request(
        &mut out,
        &ZoneSetRequest {
            id: 1,
            mode: Mode::Heat,
            target: Some(215),
        },
    )?;
    request(
        &mut out,
        &ZoneSetRequest {
            id: 1,
            mode: Mode::Standby,
            target: None,
        },
    )?;

    writeln!(
        out,
        "\n2. Decode the reply to the zone-get do request, as the kernel writes it"
    )?;
    let living = zone(1, "living room", Mode::Heat, 215, (198, 41), &[])?;
    hex(&mut out, &living)?;
    writeln!(out, "{:#?}", Zone::decode(&living)?)?;

    writeln!(out, "\n3. Decode a dump: one message for each zone")?;
    let dump = [
        living,
        zone(2, "kitchen", Mode::Auto, 200, (211, 55), &[])?,
        zone(3, "cellar", Mode::Standby, 120, (93, 78), &["damp", "cold"])?,
    ];
    for message in &dump {
        let x = Zone::decode(message)?;
        writeln!(
            out,
            "zone {} {:?}: {:?}, target {:.1} C, now {:.1} C at {}% humidity, alerts {:?}",
            x.id,
            x.name,
            x.mode,
            f64::from(x.target) / 10.0,
            f64::from(x.sensor.temperature) / 10.0,
            x.sensor.humidity,
            x.alert
        )?;
    }

    writeln!(
        out,
        "\n4. A reply that does not agree with the spec is an error"
    )?;
    let mut extra = zone(4, "attic", Mode::Cool, 240, (260, 30), &[])?;
    put(&mut extra, 9, &[1])?;
    refused(&mut out, "one attribute more", &extra)?;
    refused(
        &mut out,
        "a mode that the enum does not have",
        &zone_with_mode(7)?,
    )?;

    Ok(())
}

fn request<R: Request>(out: &mut StdoutLock<'_>, x: &R) -> Result<(), Box<dyn Error>> {
    let mut payload = vec![];

    x.encode(&mut payload)?;
    writeln!(
        out,
        "{}: command {} of `{}`, reply `{}`, {} bytes",
        short(core::any::type_name::<R>()),
        R::COMMAND,
        R::Family::NAME,
        short(core::any::type_name::<R::Reply<'_>>()),
        payload.len()
    )?;

    hex(out, &payload)
}

fn short(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

fn hex(out: &mut StdoutLock<'_>, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    for line in bytes.chunks(16) {
        write!(out, "   ")?;
        for word in line.chunks(4) {
            write!(out, " ")?;
            for byte in word {
                write!(out, "{byte:02x}")?;
            }
        }
        writeln!(out)?;
    }

    Ok(())
}

fn zone(
    id: u32,
    name: &str,
    mode: Mode,
    target: u32,
    (temperature, humidity): (i32, u8),
    alerts: &[&str],
) -> Result<Vec<u8>, Fault> {
    let mut buf = vec![];

    put(&mut buf, ZONE_ID, &id.to_ne_bytes())?;
    put_str(&mut buf, ZONE_NAME, name)?;
    put(&mut buf, ZONE_MODE, &[u8::from(mode)])?;
    put(&mut buf, ZONE_TARGET, &target.to_ne_bytes())?;

    let sensor = Nest::begin(&mut buf, ZONE_SENSOR);
    put(&mut buf, READING_TEMPERATURE, &temperature.to_ne_bytes())?;
    put(&mut buf, READING_HUMIDITY, &[humidity])?;
    sensor.end(&mut buf)?;

    for x in alerts {
        put_str(&mut buf, ZONE_ALERT, x)?;
    }

    Ok(buf)
}

fn zone_with_mode(mode: u8) -> Result<Vec<u8>, Fault> {
    let mut buf = vec![];

    put(&mut buf, ZONE_ID, &5_u32.to_ne_bytes())?;
    put_str(&mut buf, ZONE_NAME, "garage")?;
    put(&mut buf, ZONE_MODE, &[mode])?;

    Ok(buf)
}

fn refused(out: &mut StdoutLock<'_>, what: &str, payload: &[u8]) -> Result<(), Box<dyn Error>> {
    match Zone::decode(payload) {
        Ok(x) => Err(format!("{what} was accepted: {x:?}").into()),
        Err(e) => Ok(writeln!(out, "{what}: {e}")?),
    }
}
