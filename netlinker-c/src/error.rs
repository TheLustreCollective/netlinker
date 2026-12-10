use crate::family::Mode;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Spec(#[from] netlinker_build::Error),
    #[error("the protocol level is `{found}`, but only `genetlink` is accepted")]
    Protocol { found: &'static str },
    #[error("{place}: `{key}` is not part of the plain `genetlink` level")]
    Key { place: String, key: &'static str },
    #[error(
        "{place}: `{name}` has the value {value}, but the plain `genetlink` level gives it {expected}"
    )]
    Value {
        place: String,
        name: String,
        value: u16,
        expected: u16,
    },
    #[error("{place}: `{name}` comes after the largest value, {max}")]
    TooMany {
        place: String,
        name: String,
        max: u16,
    },
    #[error("{place}: the attribute has no type")]
    NoType { place: String },
    #[error("{place}: `{name}` cannot be part of a C identifier")]
    Name { place: String, name: String },
    #[error("{place}: the C name `{name}` is a keyword of C; choose another name")]
    Keyword { place: String, name: String },
    #[error(
        "{place}: the C name `{name}` starts with `_`, and C keeps these names at file scope; choose another name"
    )]
    Reserved { place: String, name: String },
    #[error("{place}: no {kind} `{name}`")]
    Reference {
        place: String,
        kind: &'static str,
        name: String,
    },
    #[error("{place}: the check `{check}` does not apply to this attribute type")]
    Check { place: String, check: &'static str },
    #[error(
        "{place}: the enum `{definition}` has a gap between its values, so its range does not make a policy; give the request attribute `checks` with `min` or `max`"
    )]
    Gap { place: String, definition: String },
    #[error("attribute set `{set}` nests itself")]
    Cycle { set: String },
    #[error("{first} and {second} give the same C name `{name}`")]
    Collision {
        first: String,
        second: String,
        name: String,
    },
    #[error("{place}: {construct} is not supported")]
    Unsupported {
        place: String,
        construct: &'static str,
    },
    #[error(
        "{place}: the `dump` has request attributes, but the table has no policy to check them; add `dump` to `dont-validate`"
    )]
    Unvalidated { place: String },
    #[error("{place}: the `{mode}` request names the attribute `{attribute}` more than one time")]
    Repeated {
        place: String,
        mode: Mode,
        attribute: String,
    },
    #[error(
        "{place}: the `{mode}` request has only `pad` and `unused` attributes, so its policy is empty; remove these attributes from the request"
    )]
    Filler { place: String, mode: Mode },
    #[error(
        "attribute `{attribute}` nests the attribute set `{set}`, but the set has no attribute other than `pad` and `unused`, so its policy is empty; give the set another attribute"
    )]
    EmptyNest { attribute: String, set: String },
    #[error(
        "attribute set `{set}` is part of a reply, but it has no attribute other than `pad` and `unused`, so its struct is empty; give the set another attribute"
    )]
    EmptyReply { set: String },
    #[error(
        "{place}: a 64-bit attribute in a reply needs a `pad` attribute in its set, for `nla_put_u64_64bit`"
    )]
    Pad { place: String },
    #[error("{place}: {what} is {value}, outside {min}..={max}")]
    Range {
        place: String,
        what: &'static str,
        value: i128,
        min: i128,
        max: i128,
    },
    #[error("the spec has no SPDX line, but `{required}` is required")]
    NoLicense { required: String },
    #[error("the SPDX line of the spec is `{found}`, but `{required}` is required")]
    License { found: String, required: String },
    #[error(
        "the SPDX line of the spec is `{found}`, but an SPDX expression has only letters, digits, spaces and `. - + : ( )`"
    )]
    Spdx { found: String },
    #[error(
        "the spec: `{key}` gives the header `{value}`, but only a plain relative path of letters, digits and `. / _ -` is accepted"
    )]
    Header { key: &'static str, value: String },
    #[error(
        "the `{setting}` setting gives the header `{value}`, but only a plain relative path of letters, digits and `. / _ -` is accepted"
    )]
    Include {
        setting: &'static str,
        value: String,
    },
    #[error("setting `{path}`: push-values needs a `multi-attr` nest attribute of a reply")]
    ValuesNotList { path: String },
    #[error(
        "setting `{path}`: push-values needs a list of nests; a list of scalars or strings is a pulled or a pushed list"
    )]
    ValuesOfScalars { path: String },
    #[error("setting `{path}`: {place} is {shape}, but push-values needs flat items")]
    ValuesNotFlat {
        path: String,
        place: String,
        shape: &'static str,
    },
    #[error(
        "setting `{path}`: the item set `{set}` is a one_of set, but push-values needs flat items"
    )]
    ValuesOneOf { path: String, set: String },
    #[error("setting `{path}`: the list is in push and in push-values")]
    ValuesPushed { path: String },
    #[error("the settings `split-ops` and `split-ops-guard` are one choice: set one of them")]
    SplitOps,
    #[error(
        "the `policy-header` setting includes the policy header, but the settings file writes none; add `outputs.policy`"
    )]
    PolicyOutput,
    #[error("the C printer failed")]
    Print(#[from] std::fmt::Error),
    #[error("{path}: {message}")]
    Io { path: String, message: String },
    #[error("{file}: {source}")]
    Settings {
        file: String,
        #[source]
        source: Box<Error>,
    },
}
