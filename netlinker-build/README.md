# netlinker-build

Generates Rust code for generic netlink families from their YNL specs
(`Documentation/netlink/specs/*.yaml` in the Linux tree). The output uses the
[`netlinker`](../netlinker) runtime. It has no socket and no async: you bring
the transport.

For each chosen operation the output has:

| spec | Rust |
| --- | --- |
| the family | `pub enum <Family> {}` with `impl netlinker::Family` (`NAME`, `VERSION`) |
| a reply | a record `<Op>` with `impl netlinker::Decode`: one pass over the attributes |
| a request | `<Op>Request` with `impl netlinker::Encode` and `impl netlinker::Request` |
| `do` and `dump` | the marker traits `netlinker::Do` and `netlinker::Dump` |
| a nest | a record for the nested set, encodable when a request carries it |
| an enum definition | `pub enum` with `TryFrom<wire>` and `From<Enum> for wire` |

When `do` and `dump` have different replies, the records are `<Op>Do` and
`<Op>Dump`. When their requests differ, the requests are `<Op>DoRequest` and
`<Op>DumpRequest`. A mode without a reply has the reply type `()`.

Field types: integers keep their width (`uint` is `u64`, `sint` is `i64`),
`string` is `&str`, `binary` is `&[u8]`, `flag` is `bool`, `multi-attr` is
`Vec<_>`. A string or a binary borrows from the reply, so such a record has a
lifetime.

## In a build script

```toml
[dependencies]
netlinker = "0.1"

[build-dependencies]
netlinker-build = "0.1"
```

```rust,ignore
// build.rs
use netlinker_build::{configure, spec::Strict};

fn main() -> Result<(), netlinker_build::Error> {
    configure()
        .operations(["dev-get"])
        .compile::<Strict>("specs/netdev.yaml")?;

    Ok(())
}
```

```rust,ignore
// src/lib.rs
pub mod netdev {
    netlinker::include_family!("netdev");
}
```

`compile` writes `<out_dir>/<family>.rs` (`OUT_DIR` when you do not set
`out_dir`) and prints `cargo::rerun-if-changed` for the spec.

[`examples/build.rs`](../examples/build.rs) is a complete build script with
two settings, and `cargo run --example roundtrip` runs the code that it
generates.

## As a committed file

To read and review the output, or to build without the generator, write the
file once and keep a test that fails when it is stale:

```rust,ignore
// tests/fresh.rs
use netlinker_build::{configure, spec::Spec};

#[test]
fn the_committed_output_matches_the_generator() {
    let spec: Spec = std::fs::read_to_string("specs/netdev.yaml")
        .expect("the spec")
        .parse()
        .expect("a valid spec");
    let fresh = configure().generate(&spec).expect("the output");
    let path = "src/netdev.rs";

    if std::env::var_os("REFRESH").is_some() {
        std::fs::write(path, &fresh).expect("a writable file");
    }

    assert_eq!(std::fs::read_to_string(path).expect("the file"), fresh);
}
```

Include the file with `include!("netdev.rs")` in a module, so that rustfmt
does not change it.

## Settings

Each setting takes a path:

| path | means |
| --- | --- |
| `.` | the family |
| `<set\|op>` | an attribute set, an operation or a definition |
| `<set\|op>.<attribute>` | an attribute, in each record and request of that set or operation |

| setting | path | does |
| --- | --- | --- |
| `operations([..])` | — | generates only these operations (default: each operation that is not a notification or an event) |
| `unknown_attributes(Unknown::Ignore)` | — | a decoder skips an attribute that its record does not name (default: an error) |
| `rename(path, ident)` | any | a new Rust name for the family marker, a record, a request base, an enum or a field |
| `field_type(path, "Type")` | attribute | an integer field gets `Type` through `TryFrom<wire>`; a refusal is `Error::Refused` with the attribute name and the wire value; a request needs `From<Type> for wire` |
| `optional(path)` | attribute | the field is `Option<_>` in each request and reply that the path matches: absent is `None`, and a request writes it only when it is `Some` |
| `optional_request(path)` | `<op>.<attribute>` | as `optional`, in the requests of the operation only |
| `optional_reply(path)` | `<op>.<attribute>` | as `optional`, in the reply records of the operation only |
| `type_attribute(path, "#[..]")` | `.` or item | outer attributes on the generated types (`.` is each type) |
| `field_attribute(path, "#[..]")` | attribute | outer attributes on the field |
| `extern_path(path, "crate::Type")` | definition | uses your type for an enum definition and does not generate it |
| `out_dir(dir)` | — | the directory of `compile` |

A path that matches nothing in the output is an error, so a typo or a renamed
spec item does not go unseen. A `<op>.<attribute>` path applies to the request
and to the reply of that operation.

`optional_request` and `optional_reply` change one side of an operation, for
example a dump filter that a request may leave out while each reply carries
the attribute. Each of them is an error when the attribute is not on that side
of the operation, when the path names a set (the record of a set, nested ones
too, is one type for requests and replies), and on a flag or a `multi-attr`
attribute. `optional` and a one-side form on the same attribute add up: the
field is optional on each side that one of them names.

## Extensions

`Spec<X: Extension>` keeps every property of the spec. A property that the
YNL schema does not know is an error with its line and column. A family that
adds properties declares them in an `Extension`:

```rust,ignore
use netlinker_build::spec::{Extension, NoProperties, Spec};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SetKeys {
    key_rule: Option<String>,
}

struct Keys;

impl Extension for Keys {
    type AttrSet = SetKeys;
    type Attribute = NoProperties;
    type Operation = NoProperties;
}

let spec: Spec<Keys> = text.parse()?;
```

The generator ignores the extension properties; they are for your own tools.

## Not supported

The generator refuses these constructs when a chosen operation reaches them,
with an error that names the place:

- `fixed-header`, `struct` binaries
- `bitfield32`, `indexed-array`, `nest-type-value`
- `byte-order: little-endian`, and `byte-order` on `uint` or `sint`
- a `multi-attr` flag, a recursive nest
- notifications and events (`notify`, `event`); `mcast-groups` are kept in the spec only
- a command value above 255, `value-start` given by name

The spec model follows the `genetlink-legacy` schema, so a `netlink-raw`
spec (rtnetlink and similar) does not load.

Notifications, events and multicast groups are not in version 1. With no
`operations` call the generator leaves out each operation that has `notify`
or `event`: a family with notifications still generates its requests and replies. An
operation of that kind that you name in `operations` is an error.
