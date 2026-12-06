use clap::{ArgGroup, Parser};
use netlinker_c::{Builder, Error, Output, Source, configure};
use std::{io::Write as _, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    version,
    about = "Writes C code for a generic netlink family from its YNL spec"
)]
#[command(group(ArgGroup::new("outputs").required(true).multiple(true).args(["uapi", "policy", "family"])))]
struct Args {
    #[arg(help = "The YNL spec")]
    spec: PathBuf,
    #[arg(long, help = "The uAPI header to write")]
    uapi: Option<PathBuf>,
    #[arg(long, help = "The kernel policy header to write")]
    policy: Option<PathBuf>,
    #[arg(long, help = "The kernel family header to write")]
    family: Option<PathBuf>,
    #[arg(
        long,
        value_name = "MACRO",
        requires = "family",
        help = "Write `.validate` of the family header only when this macro is defined"
    )]
    validate_guard: Option<String>,
    #[arg(
        long,
        value_name = "MACRO",
        requires = "family",
        help = "Write `.resv_start_op` of the family header only when this macro is defined"
    )]
    resv_start_op_guard: Option<String>,
    #[arg(
        long,
        requires = "family",
        help = "Set `.parallel_ops` of the family header"
    )]
    parallel_ops: bool,
    #[arg(
        long,
        requires = "family",
        help = "Set `.netnsok` of the family header"
    )]
    netnsok: bool,
    #[arg(
        long,
        requires = "uapi",
        help = "Add a kernel-doc comment to each named enum"
    )]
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

type Setting = fn(Builder, &String) -> Builder;

fn run(args: &Args) -> Result<bool, Error> {
    let source = Source::read(&args.spec)?;

    let settings: [(&Option<String>, Setting); 3] = [
        (&args.licence, |b, x| b.licence(x)),
        (&args.validate_guard, |b, x| b.validate_guard(x)),
        (&args.resv_start_op_guard, |b, x| b.resv_start_op_guard(x)),
    ];

    let builder = settings
        .into_iter()
        .fold(configure(), |builder, (x, set)| match x {
            Some(x) => set(builder, x),
            None => builder,
        })
        .kernel_doc(args.kernel_doc)
        .parallel_ops(args.parallel_ops)
        .netnsok(args.netnsok);

    let outputs = [
        (Output::Uapi, &args.uapi),
        (Output::Policy, &args.policy),
        (Output::Family, &args.family),
    ]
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
