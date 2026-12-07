use clap::{ArgGroup, Parser};
use netlinker_c::{Builder, Difference, Error, Output, Source, configure};
use std::{
    io::Write as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    version,
    about = "Writes C code for a generic netlink family from its YNL spec"
)]
#[command(group(ArgGroup::new("kernel").multiple(true).args(["policy", "family"])))]
#[command(group(ArgGroup::new("outputs").required(true).multiple(true).args(["uapi", "policy", "family", "user", "runtime"])))]
struct Args {
    #[arg(help = "The YNL spec", required_unless_present = "runtime")]
    spec: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The uAPI header to write")]
    uapi: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The kernel policy header to write")]
    policy: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The kernel family header to write")]
    family: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The libnl3 user header to write")]
    user: Option<PathBuf>,
    #[arg(long, help = "The libnl3 runtime header to write; it needs no spec")]
    runtime: Option<PathBuf>,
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
        value_name = "PATH",
        requires = "user",
        help = "The include path of the runtime header in the user header [default: netlinker.h]"
    )]
    runtime_header: Option<String>,
    #[arg(
        long = "sized-read",
        value_name = "OPERATION",
        requires = "user",
        help = "Read each datagram of this operation of the user header at its size; repeat it for more operations"
    )]
    sized_reads: Vec<String>,
    #[arg(
        long,
        value_name = "PREFIX",
        requires = "kernel",
        help = "Write this prefix before the uAPI include of the policy and family headers"
    )]
    kernel_include_prefix: Option<String>,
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

fn same(path: &Path, x: Option<Difference>) -> bool {
    match x {
        Some(difference) => {
            _ = writeln!(std::io::stderr(), "{}: {difference}", path.display());

            false
        }
        None => true,
    }
}

fn run(args: &Args) -> Result<bool, Error> {
    let source = args.spec.as_ref().map(Source::read).transpose()?;

    let settings: [(&Option<String>, Setting); 5] = [
        (&args.licence, |b, x| b.licence(x)),
        (&args.validate_guard, |b, x| b.validate_guard(x)),
        (&args.resv_start_op_guard, |b, x| b.resv_start_op_guard(x)),
        (&args.runtime_header, |b, x| b.runtime_header(x)),
        (&args.kernel_include_prefix, |b, x| {
            b.kernel_include_prefix(x)
        }),
    ];

    let builder = settings
        .into_iter()
        .fold(configure(), |builder, (x, set)| match x {
            Some(x) => set(builder, x),
            None => builder,
        })
        .kernel_doc(args.kernel_doc)
        .parallel_ops(args.parallel_ops)
        .netnsok(args.netnsok)
        .sized_reads(&args.sized_reads);

    let outputs = source.iter().flat_map(|source| {
        [
            (Output::Uapi, &args.uapi),
            (Output::Policy, &args.policy),
            (Output::Family, &args.family),
            (Output::User, &args.user),
        ]
        .into_iter()
        .filter_map(move |(x, path)| path.as_ref().map(|path| (source, x, path)))
    });

    let mut all = true;

    for (source, x, path) in outputs {
        match args.check {
            true => all &= same(path, builder.check(source, x, path)?),
            false => builder.write(source, x, path)?,
        }
    }

    if let Some(path) = &args.runtime {
        match args.check {
            true => all &= same(path, builder.check_runtime(path)?),
            false => builder.write_runtime(path)?,
        }
    }

    Ok(all)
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
