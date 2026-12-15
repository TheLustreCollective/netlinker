# netlinker-build

[![crates.io](https://img.shields.io/crates/v/netlinker-build.svg)](https://crates.io/crates/netlinker-build)
[![docs.rs](https://img.shields.io/docsrs/netlinker-build)](https://docs.rs/netlinker-build)

Generates Rust types, codecs, and an async client for Linux generic netlink
families from YNL specs (`Documentation/netlink/specs/*.yaml` in the Linux
kernel tree).

The generated code targets the [`netlinker`](https://docs.rs/netlinker) runtime and works over any transport
you plug in.

For each selected operation, the generator emits:

| YNL construct        | Generated Rust                                                                                              |
| -------------------- | ----------------------------------------------------------------------------------------------------------- |
| Family               | Empty `pub enum` named after the family, implementing `netlinker::Family` (`NAME`, `VERSION`, `OPERATIONS`) |
| Reply                | Struct named after the operation, with single-pass `netlinker::Decode`                                      |
| Request              | Struct named after the operation plus `Request`, implementing `netlinker::Encode` and `netlinker::Request`  |
| `do` / `dump`        | `netlinker::Do` and `netlinker::Dump` marker traits                                                         |
| Nested attribute set | Struct for the nested set (also implements `Encode` if used in a request)                                   |
| Enum definition      | `pub enum` with `TryFrom<wire>`, `From<Enum> for wire`, and `const fn name` that gives the entry name       |
| Operations           | Client named after the family plus `Client`, with async methods for each operation and mode                 |

Type names are the spec name in PascalCase, so the operation `zone-get` gives
the structs `ZoneGet` and `ZoneGetRequest`, and the family `netdev` gives
`Netdev` and `NetdevClient`.

Client methods use the snake-case operation name, with `_dump` appended for
dump mode (so `zone-get` becomes `zone_get` and `zone_get_dump`). Operations
whose request has no attributes take no arguments. `rename` changes type names
without changing method names; two operations that resolve to the same method
name are rejected.

Names must be unique within every list in a spec (definitions, enum entries and
struct members, multicast groups, attribute sets, attributes within a set, and
operations). Duplicates fail with `Error::Repeated`, naming the list and the
colliding item.

Two flags control what gets emitted:

- `build_client(false)` skips the generated client if you're driving your own
  transport loop. (Default: `true`.)
- `build_server(true)` adds `Encode` impls to reply structs so you can script
  typed replies in tests with `netlinker::Replay`. Any `field_type` or
  `extern_path` type appearing in a reply must then also implement
  `From<Type> for wire` and `Copy`. (Default: `false`.)

When an operation's `do` and `dump` modes have different reply shapes, their
structs take the suffixes `Do` and `Dump` (and `DoRequest` / `DumpRequest`
when requests differ), so `zone-get` gives `ZoneGetDo` and `ZoneGetDump`.
Modes without a reply use `()`.

Field types map straightforwardly: fixed-width integers keep their width,
`uint` is `u64`, `sint` is `i64`, `string` is `&str`, `binary` is `&[u8]`,
`flag` is `bool`, and `multi-attr` is `Vec<_>`. Strings and binaries borrow
from the reply buffer, so structs containing them carry a lifetime parameter.

A `string` attribute must end with its zero byte and hold no other zero byte,
as the kernel puts it; with `checks: { unterminated-ok: true }` on the
attribute, the reader also takes it without that last zero byte. The writer
refuses a string with a zero byte inside. The Rust reader also refuses a
string that is not UTF-8: the spec names no encoding, and the C reader passes
the bytes on as they are. Use the `binary` type for an attribute that holds
other bytes.

## Using it in `build.rs`

```sh
cargo add netlinker
cargo add --build netlinker-build
```

Keep both crates on the same version so the generated code matches the runtime.
Enable the `transport` feature on `netlinker` if you want `Client::connect()`
on Linux.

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

`compile` writes `<out_dir>/<family>.rs` (`OUT_DIR` by default) and prints
`cargo::rerun-if-changed` for the spec file. `from_settings` configures the
builder from a [settings file](#settings-file) instead.

For a working example, see
[`examples/build.rs`](https://github.com/TheLustreCollective/netlinker/blob/main/examples/build.rs)
and run `cargo run --example client` or `cargo run --example roundtrip` in a
checkout of this repo.

## Checking in the generated file

If you'd rather inspect diffs in code review or avoid running codegen at build
time, generate the file into your source tree and guard it with a freshness
test:

```rust,ignore
// tests/fresh.rs
use netlinker_build::{configure, spec::Spec};

#[test]
fn the_committed_output_matches_the_generator() {
    let spec: Spec = include_str!("../specs/netdev.yaml")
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

Pull it in with `include!("netdev.rs")` inside a module so `rustfmt` skips it.

## Settings

Settings that target specific items take a dot-separated path:

| Path                    | Targets                                                          |
| ----------------------- | ---------------------------------------------------------------- |
| `.`                     | The family                                                       |
| `<set\|op>`             | An attribute set, operation, or definition                       |
| `<set\|op>.<attribute>` | An attribute on every request and reply of that set or operation |

| Setting                               | Path               | Effect                                                                                                                                                               |
| ------------------------------------- | ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `operations([..])`                    | —                  | Generate only the listed operations (default: all operations but notifications and events with `do` or `dump`)                                                       |
| `build_client(false)`                 | —                  | Omit the generated client (default: `true`)                                                                                                                          |
| `build_server(true)`                  | —                  | Also implement `Encode` for reply structs (default: `false`)                                                                                                         |
| `visibility(Visibility::Crate)`       | —                  | Emit `pub(crate)` on generated items, fields, and methods, which helps in private modules when `unreachable_pub` is denied (default: `Visibility::Public`)           |
| `unknown_attributes(Unknown::Ignore)` | —                  | Ignore unrecognized attributes during decode instead of failing (default: `Unknown::Deny`)                                                                           |
| `rename(path, ident)`                 | any                | Override the Rust name of the family marker, a struct, a request base, an enum, or a field                                                                           |
| `field_type(path, "Type")`            | attribute          | Convert an integer field via `TryFrom<wire>` (failures produce `Error::Refused` with the attribute name and wire value); requests also require `From<Type> for wire` |
| `optional(path)`                      | attribute          | Wrap the field in `Option<_>` on every matching request and reply (`None` when absent; skipped on encode when `None`)                                                |
| `optional_request(path)`              | `<op>.<attribute>` | Same as `optional`, but only on the operation's requests                                                                                                             |
| `optional_reply(path)`                | `<op>.<attribute>` | Same as `optional`, but only on the operation's replies                                                                                                              |
| `one_of(path)`                        | nested set         | Add an enum `<Record>OneOf` with one variant for each attribute, and `TryFrom<Record>` that fails with `Error::OneOf` unless exactly one is present                  |
| `type_attribute(path, "#[..]")`       | `.` or item        | Add outer attributes to generated types (`.` applies to every type)                                                                                                  |
| `field_attribute(path, "#[..]")`      | attribute          | Add outer attributes to a field                                                                                                                                      |
| `extern_path(path, "crate::Type")`    | definition         | Map a spec enum to an existing Rust type instead of generating it                                                                                                    |
| `out_dir(dir)`                        | —                  | Override the output directory for `compile`                                                                                                                          |

Any path that doesn't match anything in the generated output is an error, so
typos and stale renames get caught right away. An `<op>.<attribute>` path
applies to both the request and the reply of that operation.

Use `optional_request` and `optional_reply` when only one direction is
optional, such as a dump filter that callers can omit even though every reply
includes the field. Both reject paths where the attribute doesn't appear on
that side, paths targeting an attribute set (sets, including nested ones, share
a single struct across requests and replies), and `flag` or `multi-attr`
fields. Combining `optional` with a one-sided form makes the field optional on
every side either setting covers.

`one_of` is for a set whose nests the kernel sends one at a time. Each
attribute must be `optional`, so a `flag` or `multi-attr` one is an error:
`configure().optional("via.wire").optional("via.radio").one_of("via")` gives
`enum ViaOneOf<'a> { Wire(Wire), Radio(Radio<'a>) }`. The enum takes the
derives, `type_attribute`s and visibility of the record; requests keep the
record.

## Settings file

A settings file holds every setting of one spec, for both generators:
`netlinker-build` reads `spec`, `records` and `rust`, and `netlinker-c` reads
`spec`, `records` and `c`. Both read the same file with the same parser, so the
Rust reader and the C writer of a family agree about which field is optional.
The parser is strict: an unknown key in any section is an error that names the
file and the key. Each key except `spec` is optional, and an absent key keeps
the default of the builder. The keys have the names of the flags of the
`netlinker-c` command line and of the setters of the builders. A path that
names nothing, or that a setting refuses, gives the error of the builder,
after the name of the settings file.

| Key                        | Read by           | Value                                 | Default        | Same as                                             |
| -------------------------- | ----------------- | ------------------------------------- | -------------- | --------------------------------------------------- |
| `spec`                     | both              | path, relative to the settings file   | required       | the spec argument                                   |
| `records.optional`         | both              | list of paths                         | `[]`           | `optional` / `--optional`                           |
| `records.optional-request` | both              | list of `<op>.<attribute>` paths      | `[]`           | `optional_request` / `--optional-request`           |
| `records.optional-reply`   | both              | list of `<op>.<attribute>` paths      | `[]`           | `optional_reply` / `--optional-reply`               |
| `records.one-of`           | both              | list of attribute sets                | `[]`           | `one_of` / `--one-of`                               |
| `rust.operations`          | `netlinker-build` | list of operations                    | all operations | `operations`                                        |
| `rust.build-client`        | `netlinker-build` | `true` or `false`                     | `true`         | `build_client`                                      |
| `rust.build-server`        | `netlinker-build` | `true` or `false`                     | `false`        | `build_server`                                      |
| `rust.unknown-attributes`  | `netlinker-build` | `deny` or `ignore`                    | `deny`         | `unknown_attributes`                                |
| `rust.visibility`          | `netlinker-build` | `public` or `crate`                   | `public`       | `visibility`                                        |
| `rust.rename`              | `netlinker-build` | map of path to identifier             | `{}`           | `rename`                                            |
| `rust.field-type`          | `netlinker-build` | map of path to Rust type              | `{}`           | `field_type`                                        |
| `rust.type-attribute`      | `netlinker-build` | map of path to outer attributes       | `{}`           | `type_attribute`                                    |
| `rust.field-attribute`     | `netlinker-build` | map of path to outer attributes       | `{}`           | `field_attribute`                                   |
| `rust.extern-path`         | `netlinker-build` | map of path to Rust path              | `{}`           | `extern_path`                                       |
| `c.license`                | `netlinker-c`     | SPDX expression                       | none           | `license` / `--license`                             |
| `c.validate-guard`         | `netlinker-c`     | macro                                 | none           | `validate_guard` / `--validate-guard`               |
| `c.resv-start-op-guard`    | `netlinker-c`     | macro                                 | none           | `resv_start_op_guard` / `--resv-start-op-guard`     |
| `c.split-ops`              | `netlinker-c`     | `true` or `false`                     | `false`        | `split_ops` / `--split-ops`                         |
| `c.split-ops-guard`        | `netlinker-c`     | macro; not with `c.split-ops: true`   | none           | `split_ops_guard` / `--split-ops-guard`             |
| `c.parallel-ops`           | `netlinker-c`     | `true` or `false`                     | `false`        | `parallel_ops` / `--parallel-ops`                   |
| `c.netnsok`                | `netlinker-c`     | `true` or `false`                     | `false`        | `netnsok` / `--netnsok`                             |
| `c.reply-header`           | `netlinker-c`     | include path                          | none           | `reply_header` / `--reply-header`                   |
| `c.runtime-header`         | `netlinker-c`     | include path                          | `netlinker.h`  | `runtime_header` / `--runtime-header`               |
| `c.sized-reads`            | `netlinker-c`     | list of operations                    | `[]`           | `sized_reads` / `--sized-read`                      |
| `c.kernel-include-prefix`  | `netlinker-c`     | prefix                                | none           | `kernel_include_prefix` / `--kernel-include-prefix` |
| `c.kernel-doc`             | `netlinker-c`     | `true` or `false`                     | `false`        | `kernel_doc` / `--kernel-doc`                       |
| `c.push`                   | `netlinker-c`     | list of `<set\|op>.<attribute>` paths | `[]`           | `push` / `--push`                                   |
| `c.push-values`            | `netlinker-c`     | list of `<set\|op>.<attribute>` paths | `[]`           | `push_values` / `--push-values`                     |
| `c.partial`                | `netlinker-c`     | list of `<op>.<attribute>` paths      | `[]`           | `partial` / `--partial`                             |
| `c.outputs.uapi`           | `netlinker-c`     | path, relative to `--root`            | not written    | `--uapi`                                            |
| `c.outputs.policy`         | `netlinker-c`     | path, relative to `--root`            | not written    | `--policy`                                          |
| `c.outputs.family`         | `netlinker-c`     | path, relative to `--root`            | not written    | `--family`                                          |
| `c.outputs.reply`          | `netlinker-c`     | path, relative to `--root`            | not written    | `--reply`                                           |
| `c.outputs.user`           | `netlinker-c`     | path, relative to `--root`            | not written    | `--user`                                            |
| `c.outputs.runtime`        | `netlinker-c`     | path, relative to `--root`            | not written    | `--runtime`                                         |

The stock family of the tests of this repository
(`netlinker-c/tests/reply/stock.settings.yaml`):

```yaml
spec: stock.yaml
records:
  optional:
    - optionals.weight
    - optionals.note
    - optionals.extra
    - optionals.parent
    - owner.alias
    - route.wire
    - route.hops
    - counter.limit
  one-of: [route]
rust:
  build-server: true
c:
  reply-header: stock_nl_reply.h
  outputs:
    uapi: stock.h
    policy: stock_nl_policy.h
    family: stock_nl_family.h
    reply: stock_nl_reply.h
    user: stock_nl_user.h
    runtime: netlinker.h
```

A make rule writes and checks the C headers:

```make
headers:
	netlinker-c --settings stock.settings.yaml
check-headers:
	netlinker-c --settings stock.settings.yaml --check
```

A `build.rs` compiles the Rust family from the same file, and cargo runs it
again when the settings file or the spec changes:

```rust,ignore
netlinker_build::from_settings("stock.settings.yaml")?.compile::<Strict>()?;
```

## Spec extensions

`Spec<X: Extension>` preserves all properties in the YAML file. Unknown fields
fail with a line and column error by default, so if your family carries custom
metadata, declare it with an `Extension`:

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

The generator ignores extension fields; they're just parsed and kept around for
your own tooling.

## Capture text

With the cargo feature `text` (off by default), the module `text` turns a
capture that `netlinker::Record` wrote into YAML, and that YAML back into the
same bytes:

```rust,ignore
use netlinker_build::{spec::Spec, text};

let specs: [Spec; 1] = [std::fs::read_to_string("thermostat.yaml")?.parse()?];
let yaml = text::to_text(&capture, &specs)?;
let replay = netlinker::Replay::from_capture(text::to_capture(&yaml, &specs)?)?;
```

The text names what the specs describe, and only when the named form gives
back the recorded bytes; anything else stays hex at the smallest unit (one
attribute, a message payload, or a whole datagram). So a capture of a family
with no spec, or a malformed message, still turns into text and back; an
attribute that a spec does not have appears as an item like
`- "0800090001020304"`. The `nlctrl` exchange in the capture gives the family
ids.

Values are named down to 10 nest levels; a deeper part stays hex.
The reader refuses a family name above 1,024 bytes (the YAML limit for a key).

The module knows the whole control family `nlctrl` (its operations, attribute
sets, flags, and policy dump), so a caller gives no spec for it. A spec with
the name `nlctrl` from the caller replaces the one in the module: a newer
kernel can add attributes, and the caller can then describe them.

The capture of `examples/examples/text.rs` reads:

```yaml
netlinker-capture: 1
families:
  nlctrl: 16
  thermostat: 28
entries:
  - sent:
      - family: nlctrl
        command: getfamily
        flags: [request, ack]
        seq: 1
        attributes:
          - family-name: thermostat
  - received:
      - family: nlctrl
        command: getfamily
        seq: 1
        attributes:
          - family-id: 28
  - received:
      - error: 0
        flags: [capped]
        seq: 1
        request:
          length: 36
          family: nlctrl
          flags: [request, ack]
          seq: 1
  - sent:
      - family: thermostat
        command: zone-get
        flags: [request, ack]
        seq: 2
        attributes:
          - id: 1
  - received:
      - family: thermostat
        command: zone-get
        seq: 2
        attributes:
          - id: 1
          - name: "living room"
          - mode: heat
          - target: 200
          - sensor:
              - temperature: 195
              - humidity: 40
  - received:
      - error: 0
        flags: [capped]
        seq: 2
        request:
          length: 28
          family: thermostat
          flags: [request, ack]
          seq: 2
```

Each entry of `entries` is one datagram, and `tail` holds the bytes of an
entry that was cut off. A received message holds the port id of the socket,
so `port` near the top gives it one time: it is the port that most received
messages hold (on a tie, the one that comes first), and it is left out when
it is 0 or when the capture has no received message. A received message
shows `port` only when it holds another port; a sent message shows `port`
only when it is not 0. Give the socket a fixed port (`netlinker::Port`) and
the text of a new capture is the same each time.

A message is one of `family`, `error`, `done`, or `type` (a number) with
`payload` in hex. An error or a dump end shows its code, and the extended ack
under `ext-ack` (such as `- msg: "bad id"`).

The reader needs `seq`, and takes these defaults when a key is missing:
`flags` 0, `port` as above, `version` the spec version (1 with no spec), and no
`attributes`. It writes nest attributes with the nested bit, except under
`no-nested-bit` (a nest that was recorded without the bit), `uint` and `sint`
in 4 bytes when the value fits, strings with one zero byte at the end, and
zero padding. A name that the specs do not know, a value out of range, or a
wrong layout gives a `text::Error` with the entry, the message, and the key.

## Limitations

If a selected operation reaches any of these constructs, generation fails with
the location:

- `fixed-header` and `struct` binaries
- `bitfield32`, `indexed-array`, and `nest-type-value`
- `byte-order: little-endian`, and `byte-order` on `uint` or `sint`
- `multi-attr` flags and recursive nests
- Notifications (`notify`), and events with `do` or `dump`; `mcgrp` and
  `mcast-groups` are parsed into the spec model only
- Command values above 255, or `value-start` given by name

An event operation is different: a command above 255 fails also when the
operation is not selected, and `fixed-header` on it is not an error, because
the event gives no type.

The parser reads the three generic netlink levels (`genetlink`, `genetlink-c`,
`genetlink-legacy`); the generator targets plain `genetlink` and refuses the
constructs above. A `netlink-raw` spec (such as `rtnetlink`) does not parse.

An event operation has `event`, and no `do`, `dump` or `notify`. It is a message that the kernel sends on its own, with its
own command number. A dump that can wait sends one as its first message, so
that the first read returns at once. The generated family lists the command of
each event operation in `Family::EVENTS`, and a dump skips a message with one
of these commands. `Family::OPERATIONS` has one `netlinker::Operation` for
each mode of each operation of the spec, in spec order, also for an operation
that `operations(...)` leaves out: its name, command, kind (`Do`, `Dump`, or
`Event` for an `event` or `notify` operation) and permission (from `flags`).
An event operation gives no request or reply type, and
naming it in `operations(...)` is not an error. An event is skipped by the
readers today; its attributes are not given to a caller yet. The client joins
no multicast group, so the `mcgrp` of an event operation is not used.

Notifications, events with `do` or `dump`, and multicast groups aren't
supported. When you don't pass `operations(...)`, operations with `notify`, and
events with `do` or `dump`, are skipped automatically so you still get the rest
of the family. Explicitly naming one in `operations(...)` is an error.
