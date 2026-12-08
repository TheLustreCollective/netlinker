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
#[command(group(ArgGroup::new("kernel").multiple(true).args(["policy", "family", "reply"])))]
#[command(group(ArgGroup::new("outputs").required(true).multiple(true).args(["uapi", "policy", "family", "reply", "user", "runtime"])))]
struct Args {
    #[arg(help = "The YNL spec", required_unless_present = "runtime")]
    spec: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The uAPI header to write")]
    uapi: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The kernel policy header to write")]
    policy: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The kernel family header to write")]
    family: Option<PathBuf>,
    #[arg(long, requires = "spec", help = "The kernel reply header to write")]
    reply: Option<PathBuf>,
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
        requires = "family",
        help = "Include this reply header in the family header and write the message function of each reply"
    )]
    reply_header: Option<String>,
    #[arg(
        long,
        value_name = "PATH",
        requires = "reply",
        help = "Make the reply field `<set|op>.<attribute>` optional; repeat it for more fields"
    )]
    optional: Vec<String>,
    #[arg(
        long,
        value_name = "PATH",
        requires = "reply",
        help = "As --optional, for the requests of one operation only (`<op>.<attribute>`)"
    )]
    optional_request: Vec<String>,
    #[arg(
        long,
        value_name = "PATH",
        requires = "reply",
        help = "As --optional, for the replies of one operation only (`<op>.<attribute>`)"
    )]
    optional_reply: Vec<String>,
    #[arg(
        long,
        value_name = "SET",
        requires = "reply",
        help = "Write the record of this attribute set as a choice of one attribute; repeat it for more sets"
    )]
    one_of: Vec<String>,
    #[arg(
        long,
        value_name = "PATH",
        requires = "reply",
        help = "Write the reply list `<set|op>.<attribute>` as a pushed list: the handler walks the items and gives each one to a generated function; repeat it for more lists"
    )]
    push: Vec<String>,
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

    let settings: [(&Option<String>, Setting); 6] = [
        (&args.licence, |b, x| b.licence(x)),
        (&args.validate_guard, |b, x| b.validate_guard(x)),
        (&args.resv_start_op_guard, |b, x| b.resv_start_op_guard(x)),
        (&args.runtime_header, |b, x| b.runtime_header(x)),
        (&args.reply_header, |b, x| b.reply_header(x)),
        (&args.kernel_include_prefix, |b, x| {
            b.kernel_include_prefix(x)
        }),
    ];

    let paths: [(&Vec<String>, Setting); 5] = [
        (&args.optional, |b, x| b.optional(x)),
        (&args.optional_request, |b, x| b.optional_request(x)),
        (&args.optional_reply, |b, x| b.optional_reply(x)),
        (&args.one_of, |b, x| b.one_of(x)),
        (&args.push, |b, x| b.push(x)),
    ];

    let builder = paths
        .into_iter()
        .flat_map(|(xs, set)| xs.iter().map(move |x| (Some(x.clone()), set)))
        .chain(settings.into_iter().map(|(x, set)| (x.clone(), set)))
        .fold(configure(), |builder, (x, set)| match x {
            Some(x) => set(builder, &x),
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
            (Output::Reply, &args.reply),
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
