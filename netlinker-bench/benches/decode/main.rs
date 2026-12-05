use clap::Parser as _;
use hotpath::{Format, HotpathGuardBuilder, json::JsonReport};
use netlinker_bench::{
    counts::{self, Error as CountError, ITERATIONS, Id, Unit},
    get, routine, set, stat,
};
use std::{
    hint::black_box,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus},
};

#[global_allocator]
static ALLOCATOR: hotpath::CountingAllocator = hotpath::CountingAllocator::with(std::alloc::System);

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)]
    Count(#[from] CountError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Netlink(#[from] netlinker::Error),
    #[error(
        "this build counts nothing: build it with the feature hotpath-alloc or hotpath-callgrind"
    )]
    NoCounter,
    #[error(
        "this build has hotpath-alloc and hotpath-callgrind; each count needs a build of its own"
    )]
    TwoCounters,
    #[cfg(not(feature = "capture"))]
    #[error("{0} needs a build with the feature capture")]
    NoCapture(Id),
    #[error("{id}: the run failed with {status}")]
    Run { id: Id, status: ExitStatus },
    #[error("the allocation counts differ from what the bench holds: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))]
    Changed(Vec<Id>),
}

struct Report(Option<PathBuf>);

impl Report {
    fn measure<I, O>(&self, mut setup: impl FnMut() -> I, routine: impl Fn(I) -> O) {
        let builder = HotpathGuardBuilder::new("decode").functions_limit(0);

        let guard = match &self.0 {
            Some(path) => builder.format(Format::Json).output_path(path),
            None => builder,
        }
        .build();

        for _ in 0..ITERATIONS {
            let input = black_box(setup());

            drop(black_box(routine(input)));
        }

        drop(guard);
    }
}

#[cfg(feature = "capture")]
fn replay(report: &Report, requests: usize) -> Result<(), Error> {
    use netlinker_bench::replay::{routine, session};
    use std::sync::Arc;

    let x = session(requests)?;
    let request = set();

    report.measure(|| (Arc::clone(&x), &request, requests), routine);

    Ok(())
}

fn run(id: Id, report: &Report) -> Result<(), Error> {
    match id {
        Id::DecodeStat => {
            let x = stat();

            report.measure(|| x.as_slice(), routine::decode_stat);
        }
        Id::DecodeGet => {
            let x = get();

            report.measure(|| x.as_slice(), routine::decode_get);
        }
        Id::EncodeSet => {
            let x = set();

            report.measure(|| (&x, Vec::with_capacity(256)), routine::encode_set);
        }
        #[cfg(feature = "capture")]
        Id::ReplayTen => replay(report, 10)?,
        #[cfg(feature = "capture")]
        Id::ReplayThousand => replay(report, 1000)?,
        #[cfg(not(feature = "capture"))]
        Id::ReplayTen | Id::ReplayThousand => return Err(Error::NoCapture(id)),
    }

    Ok(())
}

fn counter() -> Result<Unit, Error> {
    match (
        cfg!(feature = "hotpath-alloc"),
        cfg!(feature = "hotpath-callgrind"),
    ) {
        (true, false) => Ok(Unit::Allocations),
        (false, true) => Ok(Unit::Instructions),
        (false, false) => Err(Error::NoCounter),
        (true, true) => Err(Error::TwoCounters),
    }
}

fn child(unit: Unit, exe: &Path, callgrind: &Path) -> Command {
    match unit {
        Unit::Allocations => {
            let mut x = Command::new(exe);

            x.env("HOTPATH_ALLOC_METRIC", "count");

            x
        }
        Unit::Instructions => {
            let out = callgrind.join("callgrind.out.%p");

            let mut x = Command::new("valgrind");

            x.args(["-q", "--tool=callgrind", "--instr-atstart=no"])
                .arg(format!("--callgrind-out-file={}", out.display()))
                .arg(exe)
                .env("HOTPATH_CALLGRIND_OUT_FILE", out);

            x
        }
    }
}

fn counts(out: &Path, callgrind: Option<&Path>) -> Result<(), Error> {
    let unit = counter()?;

    let exe = std::env::current_exe()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("decode");
    let callgrind = callgrind.unwrap_or(&dir);

    let counts = Id::BUILT
        .into_iter()
        .map(|id| {
            let name = id.to_string().replace('/', "_");
            let report = dir.join(format!("{name}.json"));
            let callgrind = callgrind.join(&name);

            std::fs::create_dir_all(&callgrind)?;

            let status = child(unit, &exe, &callgrind)
                .args(["run", &id.to_string(), "--report"])
                .arg(&report)
                .status()?;

            if !status.success() {
                return Err(Error::Run { id, status });
            }

            let report: JsonReport = serde_json::from_slice(&std::fs::read(&report)?)?;

            Ok((id, counts::count(&report, unit, id)?))
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let bmf = counts::bmf(unit, counts);

    let mut json = serde_json::to_vec_pretty(&bmf)?;

    json.push(b'\n');

    std::fs::write(out, json)?;

    match unit {
        Unit::Allocations => match counts::gate(&bmf, Id::BUILT) {
            changed if changed.is_empty() => Ok(()),
            changed => Err(Error::Changed(changed)),
        },
        Unit::Instructions => Ok(()),
    }
}

#[derive(clap::Parser)]
#[command(arg_required_else_help = true)]
enum Args {
    List,
    Run {
        id: Id,
        #[arg(long)]
        report: Option<PathBuf>,
    },
    Counts {
        out: PathBuf,
        #[arg(long)]
        callgrind: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let result = match Args::parse_from(std::env::args_os().filter(|x| x != "--bench")) {
        Args::List => {
            Id::BUILT.into_iter().for_each(|x| println!("{x}"));

            Ok(())
        }
        Args::Run { id, report } => run(id, &Report(report)),
        Args::Counts { out, callgrind } => counts(&out, callgrind.as_deref()),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");

            ExitCode::FAILURE
        }
    }
}
