use netlinker_build::{configure, spec::Strict};

fn main() -> Result<(), netlinker_build::Error> {
    configure()
        // A reply is one zone, so `Zone` reads better than `ZoneGet`.
        .rename("zone-get", "Zone")
        // A user may change the mode of a zone and keep its target.
        .optional_request("zone-set.target")
        // The examples script replies, so the replies encode too.
        .build_server(true)
        .compile::<Strict>("specs/thermostat.yaml")?;

    Ok(())
}
