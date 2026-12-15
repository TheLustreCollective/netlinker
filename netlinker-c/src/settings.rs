use crate::{
    Builder, Difference, Error, Output, Source,
    builder::{against, save},
    configure,
};
use netlinker_build::settings::{C, File, Outputs, Records};
use std::path::{Path, PathBuf};

type Set = fn(Builder, &String) -> Builder;

#[derive(Clone, Copy, Debug)]
enum Target {
    Spec(Output),
    Runtime,
}

#[derive(Debug)]
pub struct Configured {
    file: PathBuf,
    source: Source,
    builder: Builder,
    outputs: Vec<(Target, PathBuf)>,
}

pub fn from_settings(file: impl AsRef<Path>) -> Result<Configured, Error> {
    let file = file.as_ref();
    let x = File::read(file)?;

    if x.c.split_ops && x.c.split_ops_guard.is_some() {
        return Err(within(file, Error::SplitOps));
    }

    if x.c.policy_header.is_some() && x.c.outputs.policy.is_none() {
        return Err(within(file, Error::PolicyOutput));
    }

    Ok(Configured {
        file: file.to_owned(),
        source: Source::named(&x.spec_file(), x.spec.display().to_string())
            .map_err(|e| within(file, e))?,
        builder: configure_with(&x.records, &x.c),
        outputs: targets(&x.c.outputs),
    })
}

pub fn configure_with(records: &Records, c: &C) -> Builder {
    let paths: &[(&Vec<String>, Set)] = &[
        (&records.optional, |b, x| b.optional(x)),
        (&records.optional_request, |b, x| b.optional_request(x)),
        (&records.optional_reply, |b, x| b.optional_reply(x)),
        (&records.one_of, |b, x| b.one_of(x)),
        (&c.push, |b, x| b.push(x)),
        (&c.push_values, |b, x| b.push_values(x)),
        (&c.partial, |b, x| b.partial(x)),
    ];

    let values: &[(&Option<String>, Set)] = &[
        (&c.license, |b, x| b.license(x)),
        (&c.validate_guard, |b, x| b.validate_guard(x)),
        (&c.resv_start_op_guard, |b, x| b.resv_start_op_guard(x)),
        (&c.split_ops_guard, |b, x| b.split_ops_guard(x)),
        (&c.runtime_header, |b, x| b.runtime_header(x)),
        (&c.policy_header, |b, x| b.policy_header(x)),
        (&c.reply_header, |b, x| b.reply_header(x)),
        (&c.kernel_include_prefix, |b, x| b.kernel_include_prefix(x)),
    ];

    paths
        .iter()
        .flat_map(|&(xs, set)| xs.iter().map(move |x| (x, set)))
        .chain(
            values
                .iter()
                .filter_map(|&(x, set)| x.as_ref().map(|x| (x, set))),
        )
        .fold(configure().split_ops(c.split_ops), |b, (x, set)| set(b, x))
        .kernel_doc(c.kernel_doc)
        .parallel_ops(c.parallel_ops)
        .netnsok(c.netnsok)
        .sized_reads(&c.sized_reads)
}

fn within(file: &Path, e: Error) -> Error {
    Error::Settings {
        file: file.display().to_string(),
        source: Box::new(e),
    }
}

fn targets(x: &Outputs) -> Vec<(Target, PathBuf)> {
    [
        (Target::Spec(Output::Uapi), &x.uapi),
        (Target::Spec(Output::Policy), &x.policy),
        (Target::Spec(Output::Family), &x.family),
        (Target::Spec(Output::Reply), &x.reply),
        (Target::Spec(Output::User), &x.user),
        (Target::Runtime, &x.runtime),
    ]
    .into_iter()
    .filter_map(|(x, path)| path.clone().map(|path| (x, path)))
    .collect()
}

impl Configured {
    fn generate(&self, x: Target) -> Result<String, Error> {
        match x {
            Target::Spec(x) => self.builder.generate(&self.source, x),
            Target::Runtime => self.builder.runtime(),
        }
    }

    pub fn write(&self, root: impl AsRef<Path>) -> Result<(), Error> {
        self.outputs
            .iter()
            .try_for_each(|(x, path)| save(&root.as_ref().join(path), &self.generate(*x)?))
            .map_err(|e| within(&self.file, e))
    }

    pub fn check(&self, root: impl AsRef<Path>) -> Result<Vec<(PathBuf, Difference)>, Error> {
        self.outputs
            .iter()
            .filter_map(|(x, path)| {
                let path = root.as_ref().join(path);

                self.generate(*x)
                    .and_then(|text| against(&path, &text))
                    .transpose()
                    .map(|x| x.map(|difference| (path, difference)))
            })
            .collect::<Result<_, _>>()
            .map_err(|e| within(&self.file, e))
    }
}
