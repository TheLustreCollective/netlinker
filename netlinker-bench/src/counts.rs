use hotpath::json::{JsonFunctionsList, JsonReport};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, str::FromStr};

pub const ITERATIONS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum Id {
    DecodeStat,
    DecodeGet,
    EncodeSet,
    ReplayTen,
    ReplayThousand,
}

impl Id {
    pub const ALL: [Self; 5] = [
        Self::DecodeStat,
        Self::DecodeGet,
        Self::EncodeSet,
        Self::ReplayTen,
        Self::ReplayThousand,
    ];

    /// The ids that this build runs. A replay needs the `capture` feature of
    /// netlinker, which changes the code of each other id.
    #[cfg(not(feature = "capture"))]
    pub const BUILT: [Self; 3] = [Self::DecodeStat, Self::DecodeGet, Self::EncodeSet];
    #[cfg(feature = "capture")]
    pub const BUILT: [Self; 2] = [Self::ReplayTen, Self::ReplayThousand];

    fn routine(self) -> &'static str {
        match self {
            Self::DecodeStat => "netlinker_bench::routine::decode_stat",
            Self::DecodeGet => "netlinker_bench::routine::decode_get",
            Self::EncodeSet => "netlinker_bench::routine::encode_set",
            Self::ReplayTen | Self::ReplayThousand => "netlinker_bench::replay::routine",
        }
    }

    fn allocations(self) -> u64 {
        match self {
            Self::DecodeStat | Self::EncodeSet => 0,
            Self::DecodeGet => 3,
            Self::ReplayTen | Self::ReplayThousand => 9,
        }
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DecodeStat => "decode/stat",
            Self::DecodeGet => "decode/get",
            Self::EncodeSet => "encode/set",
            Self::ReplayTen => "replay/10",
            Self::ReplayThousand => "replay/1000",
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

impl From<Id> for String {
    fn from(x: Id) -> Self {
        x.to_string()
    }
}

impl TryFrom<String> for Id {
    type Error = Error;

    fn try_from(s: String) -> Result<Self, Error> {
        s.parse()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Allocations,
    Instructions,
}

impl Unit {
    fn section(self, report: &JsonReport) -> Option<&JsonFunctionsList> {
        match self {
            Self::Allocations => report.functions_alloc.as_ref(),
            Self::Instructions => report.functions_icount.as_ref(),
        }
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Allocations => "allocations",
            Self::Instructions => "instructions",
        })
    }
}

pub type Bmf = BTreeMap<Id, [Iteration; 1]>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Iteration {
    pub measures: BTreeMap<Unit, Metric>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metric {
    pub value: u64,
}

pub fn bmf(unit: Unit, counts: impl IntoIterator<Item = (Id, u64)>) -> Bmf {
    counts
        .into_iter()
        .map(|(id, value)| {
            let measures = BTreeMap::from([(unit, Metric { value })]);

            (id, [Iteration { measures }])
        })
        .collect()
}

pub fn count(report: &JsonReport, unit: Unit, id: Id) -> Result<u64, Error> {
    let routine = id.routine();

    let entry = unit
        .section(report)
        .ok_or(Error::NoSection(unit))?
        .data
        .iter()
        .find(|x| x.name == routine)
        .ok_or(Error::NoRow { unit, routine })?;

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

pub fn allocations(bmf: &Bmf, id: Id) -> Option<u64> {
    let [x] = bmf.get(&id)?;

    x.measures.get(&Unit::Allocations).map(|x| x.value)
}

pub fn gate(bmf: &Bmf, ids: impl IntoIterator<Item = Id>) -> Vec<Id> {
    ids.into_iter()
        .filter(|&id| allocations(bmf, id) != Some(id.allocations() * ITERATIONS))
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not a decode bench id")]
    UnknownId(String),
    #[error("the report has no {0} section")]
    NoSection(Unit),
    #[error("the {unit} section has no row {routine}")]
    NoRow { unit: Unit, routine: &'static str },
    #[error("{routine}: {calls} calls, not {ITERATIONS}")]
    Calls { routine: &'static str, calls: u64 },
    #[error("{routine}: the total {total} is not a count")]
    NotACount {
        routine: &'static str,
        total: String,
    },
}
