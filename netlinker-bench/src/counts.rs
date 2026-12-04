use hotpath::json::JsonReport;
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

pub const ITERATIONS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    DecodeStat,
    DecodeGet,
    EncodeSet,
}

impl Id {
    pub const ALL: [Self; 3] = [Self::DecodeStat, Self::DecodeGet, Self::EncodeSet];

    fn routine(self) -> &'static str {
        match self {
            Self::DecodeStat => "netlinker_bench::routine::decode_stat",
            Self::DecodeGet => "netlinker_bench::routine::decode_get",
            Self::EncodeSet => "netlinker_bench::routine::encode_set",
        }
    }

    fn allocations(self) -> u64 {
        match self {
            Self::DecodeStat | Self::EncodeSet => 0,
            Self::DecodeGet => 3,
        }
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DecodeStat => "decode/stat",
            Self::DecodeGet => "decode/get",
            Self::EncodeSet => "encode/set",
        })
    }
}

impl FromStr for Id {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|x| x.to_string() == s)
            .ok_or_else(|| Error::UnknownId(s.to_owned()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub name: String,
    pub value: u64,
}

impl Row {
    pub fn new(id: Id, value: u64) -> Self {
        Self {
            name: format!("{id}/alloc_count"),
            value,
        }
    }
}

pub fn count(report: &JsonReport, id: Id) -> Result<u64, Error> {
    let routine = id.routine();

    let entry = report
        .functions_alloc
        .as_ref()
        .ok_or(Error::NoSection)?
        .data
        .iter()
        .find(|x| x.name == routine)
        .ok_or(Error::NoRow { routine })?;

    if entry.calls != ITERATIONS {
        return Err(Error::Calls {
            routine,
            calls: entry.calls,
        });
    }

    entry.total.parse().map_err(|_| Error::NotACount {
        routine,
        total: entry.total.clone(),
    })
}

pub fn gate(rows: &[Row]) -> Vec<Row> {
    Id::ALL
        .into_iter()
        .map(|id| Row::new(id, id.allocations() * ITERATIONS))
        .filter(|x| !rows.contains(x))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not a decode bench id")]
    UnknownId(String),
    #[error("the report has no allocation section")]
    NoSection,
    #[error("the allocation section has no row {routine}")]
    NoRow { routine: &'static str },
    #[error("{routine}: {calls} calls, not {ITERATIONS}")]
    Calls { routine: &'static str, calls: u64 },
    #[error("{routine}: the total {total} is not a count")]
    NotACount {
        routine: &'static str,
        total: String,
    },
}
