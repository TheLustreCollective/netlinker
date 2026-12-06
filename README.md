# netlinker

[![codecov](https://codecov.io/gh/TheLustreCollective/netlinker/graph/badge.svg)](https://codecov.io/gh/TheLustreCollective/netlinker)
[![crates.io: netlinker](https://img.shields.io/crates/v/netlinker.svg?label=netlinker)](https://crates.io/crates/netlinker)
[![docs.rs: netlinker](https://img.shields.io/docsrs/netlinker?label=docs.rs%20netlinker)](https://docs.rs/netlinker)
[![crates.io: netlinker-build](https://img.shields.io/crates/v/netlinker-build.svg?label=netlinker-build)](https://crates.io/crates/netlinker-build)
[![docs.rs: netlinker-build](https://img.shields.io/docsrs/netlinker-build?label=docs.rs%20netlinker-build)](https://docs.rs/netlinker-build)
[![crates.io: netlinker-c](https://img.shields.io/crates/v/netlinker-c.svg?label=netlinker-c)](https://crates.io/crates/netlinker-c)
[![docs.rs: netlinker-c](https://img.shields.io/docsrs/netlinker-c?label=docs.rs%20netlinker-c)](https://docs.rs/netlinker-c)
[![Bencher](https://api.bencher.dev/v0/projects/netlinker/badge?branch=main)](https://bencher.dev/perf/netlinker)

Rust code generation for generic netlink families from their YNL specs
(the kernel format of `Documentation/netlink/specs/*.yaml`), and C code
generation for the kernel side of a family.

## Try it

```sh
cargo run --example client
cargo run --example roundtrip
cargo run --example families
```

[`examples/build.rs`](examples/build.rs) generates code from
[`examples/specs/thermostat.yaml`](examples/specs/thermostat.yaml). The
[client example](examples/examples/client.rs) calls the generated
`ThermostatClient` over `Replay` of the `replay` feature, a transport that
answers from a script of typed replies. These two examples open no socket, so they run on any OS. The
client prints:

```text
zone 1 "living room" is in Heat mode
zone 1 "living room": alerts []
zone 2 "kitchen": alerts []
zone 3 "cellar": alerts ["damp", "cold"]
zone 1 is set to heat to 21.5 C
zone 99: errno 2, Some("no such zone")
```

The [round trip example](examples/examples/roundtrip.rs) encodes a few
requests, decodes replies the way a kernel would send them, and shows the
errors you get when a reply doesn't match the spec. Its output starts like
this:

```text
Family `thermostat`, version 1

1. Encode requests
zone-get do: command 1 of `thermostat`, 8 bytes
    08000100 01000000
zone-get dump: command 1 of `thermostat`, 0 bytes
zone-set heat to 21.5 C: command 2 of `thermostat`, 24 bytes
    08000100 01000000 05000300 02000000
    08000400 d7000000
zone-set standby: command 2 of `thermostat`, 16 bytes
    08000100 01000000 05000300 01000000
```

The [families example](examples/examples/families.rs) opens a real socket
with `Client::connect()` and dumps the generic netlink families of the kernel
through a client generated from
[`examples/specs/nlctrl.yaml`](examples/specs/nlctrl.yaml). It needs Linux;
on another OS it prints one line that says so. In a Debian container it
printed:

```text
 16 nlctrl version 2
 19 dev-energymodel version 1
 21 dpll version 1
 22 netdev version 1
 23 ethtool version 1
 24 psp version 1
 25 devlink version 1
 31 net-shaper version 1
 33 tcp_metrics version 1
 34 mptcp_pm version 1
 35 drm-ras version 1
 36 binder version 1
 38 SEG6 version 1
 39 IOAM6 version 1
 40 handshake version 1
 41 TASKSTATS version 1
 42 sunrpc version 1
```

## Crates

- [`netlinker`](netlinker): the runtime that the generated code uses, with an optional socket transport for Linux.
- [`netlinker-build`](netlinker-build): the generator, for a build script or a small tool.
- [`netlinker-c`](netlinker-c): the C generator: the uAPI header and the kernel policies, from Rust or its command line tool.
- [`netlinker-bench`](netlinker-bench): allocation and instruction counts of the generated code (not published).
- [`netlinker-fixtures`](netlinker-fixtures): the sample family of the tests and the benchmarks (not published).
- [`examples`](examples): a client and a round trip through a small `thermostat` family, and a list of the families of a Linux kernel (not published).

## C for the kernel side

`netlinker-c` writes the uAPI header and the kernel request policies of a
family from the same spec, so that the kernel module and the Rust client
agree on each number. A C project uses its command line tool and keeps the
output in its tree:

```sh
cargo install netlinker-c --features cli
netlinker-c specs/x.yaml --uapi include/uapi/linux/x.h --policy x_nl_policy.h
netlinker-c specs/x.yaml --uapi include/uapi/linux/x.h --policy x_nl_policy.h --check
```

`--check` exits 1 when a committed file is stale. Only the plain `genetlink`
level is accepted; see [its README](netlinker-c/README.md).

## Development

`cargo nt` runs the tests and `cargo ci-clippy` the lints. `cargo ci-coverage`
runs the tests with line and region coverage (doctests aren't measured).
On a pull request, `codecov.yml` asks for 90% coverage of the changed lines and
lets the total fall by 1% at most.
On Linux, `cargo ci-coverage --lcov --output-path lcov.info` and then
`cargo crap --lcov lcov.info --workspace` fail when a function has a CRAP score
above 30, with the settings in [`.cargo-crap.toml`](.cargo-crap.toml).
[`.github/workflows/rust.yml`](.github/workflows/rust.yml) has every CI gate.
[`.github/workflows/bench.yml`](.github/workflows/bench.yml) runs the bench's
`counts` command once per count feature, in two builds: one without the
`replay` feature and one with it. The replay ids need the feature, and turning
it on changes the code the other ids measure. The history of those counts is
public on [Bencher](https://bencher.dev/perf/netlinker).

`slopguard scan --no-ai .` looks for patterns that are common in AI-written code,
with the settings in [`slopguard.toml`](slopguard.toml). CI runs it as a check
that is not required.

## Releasing

`netlinker`, `netlinker-build` and `netlinker-c` share one version. A release
changes two lines of the root `Cargo.toml`: `version` in `[workspace.package]`
and the `netlinker-build` line in `[workspace.dependencies]`, which holds the
same number with `=`. A merged pull request that changes them (with
`Cargo.lock`) publishes the three crates, and
[`release.yml`](.github/workflows/release.yml) makes the tags and the GitHub
release.

## License

MIT, see [LICENSE](LICENSE).
