use clap::{ArgGroup, Parser};
use netlinker_c::{Error, Output, Source, configure};
use std::{io::Write as _, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    version,
    about = "Writes C code for a generic netlink family from its YNL spec"
)]
#[command(group(ArgGroup::new("outputs").required(true).multiple(true).args(["uapi", "policy"])))]
struct Args {
    #[arg(help = "The YNL spec")]
    spec: PathBuf,
    #[arg(long, help = "The uAPI header to write")]
    uapi: Option<PathBuf>,
    #[arg(long, help = "The kernel policy header to write")]
    policy: Option<PathBuf>,
    #[arg(long, help = "Add a kernel-doc comment to each named enum")]
    kernel_doc: bool,
    #[arg(
        long,
        value_name = "SPDX",
        help = "The SPDX expression that the spec must have"
    )]
    licence: Option<String>,
    #[arg(
        long,
        help = "Write nothing; exit 1 when a file differs from the generator"
    )]
    check: bool,
}

fn run(args: &Args) -> Result<bool, Error> {
    let source = Source::read(&args.spec)?;

    let builder = match &args.licence {
        Some(x) => configure().licence(x),
        None => configure(),
    }
    .kernel_doc(args.kernel_doc);

    let outputs = [(Output::Uapi, &args.uapi), (Output::Policy, &args.policy)]
        .into_iter()
        .filter_map(|(x, path)| path.as_ref().map(|path| (x, path)));

    let mut same = true;

    for (x, path) in outputs {
        match args.check {
            true => {
                if let Some(difference) = builder.check(&source, x, path)? {
                    _ = writeln!(std::io::stderr(), "{}: {difference}", path.display());

                    same = false;
                }
            }
            false => builder.write(&source, x, path)?,
        }
    }

    Ok(same)
}

fn main() -> ExitCode {
    match run(&Args::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            _ = writeln!(std::io::stderr(), "error: {e}");

            ExitCode::from(2)
        }
    }
}
