use clap::{ArgGroup, Parser};
use netlinker_build::settings::{C, Outputs, Records};
use netlinker_c::{Difference, Error, Output, Source, configure_with, from_settings};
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
#[command(group(ArgGroup::new("outputs").multiple(true).args(["uapi", "policy", "family", "reply", "user", "runtime"])))]
#[command(group(ArgGroup::new("targets").required(true).multiple(true).args(["settings", "uapi", "policy", "family", "reply", "user", "runtime"])))]
#[command(group(ArgGroup::new("flags").multiple(true).args(["validate_guard", "resv_start_op_guard", "split_ops", "split_ops_guard", "parallel_ops", "netnsok", "policy_header", "reply_header", "optional", "optional_request", "optional_reply", "one_of", "push", "push_values", "partial", "runtime_header", "sized_reads", "kernel_include_prefix", "kernel_doc", "license"])))]
struct Args {
    #[arg(help = "The YNL spec", required_unless_present_any = ["runtime", "settings"])]
    spec: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = ["spec", "outputs", "flags"],
        help = "Write each output of this settings file, with its spec and its settings"
    )]
    settings: Option<PathBuf>,
    #[arg(
        long,
        value_name = "DIR",
        requires = "settings",
        default_value = ".",
        help = "The directory of the output paths of the settings file"
    )]
    root: PathBuf,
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
        conflicts_with = "split_ops_guard",
        help = "Write a `genl_split_ops` table with a policy for each request (Linux 6.2 or later)"
    )]
    split_ops: bool,
    #[arg(
        long,
        value_name = "MACRO",
        requires = "family",
        help = "Write the `genl_split_ops` table when this macro is defined, and the `genl_ops` table when not"
    )]
    split_ops_guard: Option<String>,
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
        help = "Include this policy header in the family header in place of a copy of its policies and readers"
    )]
    policy_header: Option<String>,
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
        requires = "reply",
        help = "Write the reply list of flat nests `<set|op>.<attribute>` as a pushed list put by value: the handler defines the `_each` function of the list and puts each item with its values; repeat it for more lists"
    )]
    push_values: Vec<String>,
    #[arg(
        long,
        value_name = "PATH",
        requires = "reply",
        help = "Let the dump reply of `<op>` stop its last list `<op>.<attribute>` at an item that does not fit: the message keeps each item before it and the dump reply function returns 1 when at least one item is in the message; repeat it for more lists"
    )]
    partial: Vec<String>,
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
    license: Option<String>,
    #[arg(
        long,
        help = "Write nothing; exit 1 when a file differs from the generator"
    )]
    check: bool,
}

fn report(path: &Path, difference: &Difference) {
    _ = writeln!(std::io::stderr(), "{}: {difference}", path.display());
}

fn same(path: &Path, x: Option<Difference>) -> bool {
    x.inspect(|difference| report(path, difference)).is_none()
}

fn sections(args: &Args) -> (Records, C) {
    (
        Records {
            optional: args.optional.clone(),
            optional_request: args.optional_request.clone(),
            optional_reply: args.optional_reply.clone(),
            one_of: args.one_of.clone(),
        },
        C {
            license: args.license.clone(),
            validate_guard: args.validate_guard.clone(),
            resv_start_op_guard: args.resv_start_op_guard.clone(),
            split_ops: args.split_ops,
            split_ops_guard: args.split_ops_guard.clone(),
            parallel_ops: args.parallel_ops,
            netnsok: args.netnsok,
            policy_header: args.policy_header.clone(),
            reply_header: args.reply_header.clone(),
            runtime_header: args.runtime_header.clone(),
            sized_reads: args.sized_reads.clone(),
            kernel_include_prefix: args.kernel_include_prefix.clone(),
            kernel_doc: args.kernel_doc,
            push: args.push.clone(),
            push_values: args.push_values.clone(),
            partial: args.partial.clone(),
            outputs: Outputs::default(),
        },
    )
}

fn settings(file: &Path, root: &Path, check: bool) -> Result<bool, Error> {
    let x = from_settings(file)?;

    match check {
        true => {
            let differences = x.check(root)?;

            for (path, difference) in &differences {
                report(path, difference);
            }

            Ok(differences.is_empty())
        }
        false => x.write(root).map(|()| true),
    }
}

fn flags(args: &Args) -> Result<bool, Error> {
    let source = args.spec.as_ref().map(Source::read).transpose()?;
    let (records, c) = sections(args);
    let builder = configure_with(&records, &c);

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

fn run(args: &Args) -> Result<bool, Error> {
    match &args.settings {
        Some(file) => settings(file, &args.root, args.check),
        None => flags(args),
    }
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

#[cfg(test)]
mod tests {
    use crate::Args;
    use clap::CommandFactory;
    use netlinker_build::settings::{C, Outputs, Records};
    use netlinker_fixtures::keys;
    use std::collections::BTreeSet;

    #[test]
    fn each_flag_of_the_command_line_has_a_key() {
        let flags: BTreeSet<String> = Args::command()
            .get_arguments()
            .map(|x| x.get_id().as_str().replace('_', "-"))
            .filter(|x| !["settings", "root", "check"].contains(&x.as_str()))
            .collect();

        let keys: BTreeSet<String> = keys::<Records>()
            .into_iter()
            .chain(keys::<C>())
            .chain(keys::<Outputs>())
            .flatten()
            .chain(["spec".to_owned()])
            .filter(|x| x != "outputs")
            .collect();

        assert_eq!(flags, keys);
    }
}
