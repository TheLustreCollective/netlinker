# netlinker-build

[![crates.io](https://img.shields.io/crates/v/netlinker-build.svg)](https://crates.io/crates/netlinker-build)
[![docs.rs](https://img.shields.io/docsrs/netlinker-build)](https://docs.rs/netlinker-build)

Generates Rust code for generic netlink families from their YNL specs
(`Documentation/netlink/specs/*.yaml` in the Linux tree). The output uses the
[`netlinker`](https://docs.rs/netlinker) runtime. The generated code encodes requests and
decodes replies, and its client sends them over a transport that you give it.

For each operation you select, the output has:

| spec | Rust |
| --- | --- |
| the family | `pub enum <Family> {}` with `impl netlinker::Family` (`NAME`, `VERSION`) |
| a reply | a record `<Op>` with `impl netlinker::Decode`: one pass over the attributes |
| a request | `<Op>Request` with `impl netlinker::Encode` and `impl netlinker::Request` |
| `do` and `dump` | the marker traits `netlinker::Do` and `netlinker::Dump` |
| a nest | a record for the nested set, encodable when a request carries it |
| an enum definition | `pub enum` with `TryFrom<wire>` and `From<Enum> for wire` |
| the operations | `<Family>Client` with one async method for each operation and mode |

The client method of an operation has its snake-case name, with `_dump` for
the dump mode: `zone-get` gives `zone_get` and `zone_get_dump`. A request with
no fields makes a method with no argument. `rename` changes the types and
keeps the method names. Two methods with one name are an error.

A name occurs only once in each list of the spec: the definitions, the
entries and members of one definition, the multicast groups, the attribute
sets, the attributes of one set, and the operations. A repeat is
`Error::Repeated`, which names the list and the name.

Two switches choose the output. `build_client(false)` leaves the client out,
for code that has its own transport loop. `build_server(true)` adds the
`Encode` of the reply records, which a test needs to script replies, for
example with `netlinker::Replay`. The client is on by default, and the reply
encoders are off. With `build_server(true)`, each `field_type` or
`extern_path` type in a reply must also give `From<Type> for wire` and `Copy`.

When `do` and `dump` have different replies, the records are `<Op>Do` and
`<Op>Dump`. When their requests differ, the requests are `<Op>DoRequest` and
`<Op>DumpRequest`. A mode without a reply has the reply type `()`.

Field types: integers keep their width (`uint` is `u64`, `sint` is `i64`),
`string` is `&str`, `binary` is `&[u8]`, `flag` is `bool`, `multi-attr` is
`Vec<_>`. Strings and binaries borrow from the reply, so a record that has
one carries a lifetime.

## In a build script

```toml
[dependencies]
netlinker = "0.2"

[build-dependencies]
netlinker-build = "0.2"
```

The generated code calls `netlinker`, so give the two crates the same version.
Add the `transport` feature of `netlinker` for `Client::connect()` on Linux.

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

`compile` writes `<out_dir>/<family>.rs` (`OUT_DIR` unless you set `out_dir`)
and prints `cargo::rerun-if-changed` for the spec.

[`examples/build.rs`](https://github.com/TheLustreCollective/netlinker/blob/main/examples/build.rs)
is a complete build script that uses two settings. In a checkout of the
repository, `cargo run --example client` and `cargo run --example roundtrip`
run the code it generates.

## As a committed file

If you want to read and review the output, or build without the generator,
write the file once and keep a test that fails when it goes stale:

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

Pull the file in with `include!("netdev.rs")` inside a module, so rustfmt
leaves it alone.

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
| `build_client(false)` | — | no `<Family>Client` (default: on) |
| `build_server(true)` | — | `Encode` for the reply records too (default: off) |
| `visibility(Visibility::Crate)` | — | each generated item, field and method is `pub(crate)`, for a private module in a crate that denies `unreachable_pub` (default: `pub`) |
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
spec item can't slip through. An `<op>.<attribute>` path applies to both the
request and the reply of that operation.

`optional_request` and `optional_reply` change one side of an operation. The
usual case is a dump filter, which a request may leave out while every reply
still carries the attribute. Either one is an error if the attribute isn't on that
side of the operation, if the path names a set (a set's record, nested ones
included, is a single type shared by requests and replies), or if the
attribute is a flag or `multi-attr`. You can use `optional` and a one-sided
form on the same attribute. The field is then optional on every side that
either of them names.

## Extensions

`Spec<X: Extension>` keeps every property of the spec. A property the YNL
schema doesn't know is an error that points at its line and column. If your
family adds properties of its own, declare them in an `Extension`:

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

The generator ignores extension properties. They're there for your own tools.

## Not supported

The generator rejects these constructs when a selected operation reaches
them, and the error says where:

- `fixed-header`, `struct` binaries
- `bitfield32`, `indexed-array`, `nest-type-value`
- `byte-order: little-endian`, and `byte-order` on `uint` or `sint`
- a `multi-attr` flag, a recursive nest
- notifications and events (`notify`, `event`); `mcast-groups` are kept in the spec only
- a command value above 255, `value-start` given by name

The spec model follows the `genetlink-legacy` schema, so a `netlink-raw`
spec (rtnetlink and friends) won't load.

Notifications, events and multicast groups aren't in version 1. Without an
`operations` call, the generator skips every operation that has `notify` or
`event`, so a family with notifications still gets its requests and replies.
Naming one of those operations in `operations` is an error.
