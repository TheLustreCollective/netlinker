use clap::Parser as _;
use hotpath::{Format, HotpathGuardBuilder, json::JsonReport};
use netlinker_bench::{
    counts::{self, Error as CountError, ITERATIONS, Id, Row},
    get, routine, set, stat,
};
use std::{
    hint::black_box,
    io::Write as _,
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
    #[error("counts need the hotpath-alloc feature")]
    NoCounter,
    #[error("{id}: the run failed with {status}")]
    Run { id: Id, status: ExitStatus },
    #[error("the counts differ from what the bench holds: {0:?}")]
    Changed(Vec<Row>),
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

fn run(id: Id, report: &Report) {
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
    }
}

fn counts(out: &Path) -> Result<(), Error> {
    if !cfg!(feature = "hotpath-alloc") {
        return Err(Error::NoCounter);
    }

    let exe = std::env::current_exe()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("decode");

    std::fs::create_dir_all(&dir)?;

    let rows = Id::ALL
        .into_iter()
        .map(|id| {
            let report = dir.join(format!("{}.json", id.to_string().replace('/', "_")));

            let status = Command::new(&exe)
                .env("HOTPATH_ALLOC_METRIC", "count")
                .args(["run", &id.to_string(), "--report"])
                .arg(&report)
                .status()?;

            if !status.success() {
                return Err(Error::Run { id, status });
            }

            let report: JsonReport = serde_json::from_slice(&std::fs::read(&report)?)?;

            Ok(Row::new(id, counts::count(&report, id)?))
        })
        .collect::<Result<Vec<_>, Error>>()?;

    let mut json = serde_json::to_vec_pretty(&rows)?;
    json.push(b'\n');
    std::fs::write(out, json)?;

    match counts::gate(&rows) {
        changed if changed.is_empty() => Ok(()),
        changed => Err(Error::Changed(changed)),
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
    },
}

fn main() -> ExitCode {
    let result = match Args::parse_from(std::env::args_os().filter(|x| x != "--bench")) {
        Args::List => Id::ALL
            .into_iter()
            .try_for_each(|x| writeln!(std::io::stdout(), "{x}"))
            .map_err(Error::from),
        Args::Run { id, report } => {
            run(id, &Report(report));

            Ok(())
        }
        Args::Counts { out } => counts(&out),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            _ = writeln!(std::io::stderr(), "{e}");

            ExitCode::FAILURE
        }
    }
}
