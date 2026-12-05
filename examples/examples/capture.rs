#[cfg(target_os = "linux")]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), netlinker::Error> {
    use netlinker::{Client, Error, Record, Replay, Transport};
    use netlinker_examples::thermostat::{Mode, Reading, ThermostatClient, Zone, ZoneDoRequest};

    const THERMOSTAT: u16 = 0x1c;

    fn kernel() -> Result<Replay, Error> {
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

        let mut x = Replay::default();

        x.family(THERMOSTAT).reply(&zone)?;

        Ok(x)
    }

    async fn name<T: Transport>(genl: &mut Client<T>) -> Result<String, Error> {
        let mut thermostat = ThermostatClient::new(genl);
        let zone = thermostat.zone_get(&ZoneDoRequest { id: 1 }).await?;

        Ok(zone.name.to_owned())
    }

    let mut genl = Client::new(Record::start(kernel()?, vec![]).await?);

    println!("recorded: zone 1 is {:?}", name(&mut genl).await?);

    let (_, capture) = genl.into_transport().finish().await?;

    println!("the capture holds {} bytes", capture.len());

    let mut genl = Client::new(Replay::from_capture(capture)?);

    println!("replayed: zone 1 is {:?}", name(&mut genl).await?);

    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("The capture example needs Linux: the recorder of a capture runs only there.");
}
