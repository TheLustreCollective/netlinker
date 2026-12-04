# netlinker

[![codecov](https://codecov.io/gh/TheLustreCollective/netlinker/graph/badge.svg)](https://codecov.io/gh/TheLustreCollective/netlinker)
[![Bencher](https://api.bencher.dev/v0/projects/netlinker/badge?branch=main)](https://bencher.dev/perf/netlinker)

Rust code generation for generic netlink families from their YNL specs
(the kernel format of `Documentation/netlink/specs/*.yaml`).

## Try it

```sh
cargo run --example roundtrip
```

[`examples/build.rs`](examples/build.rs) generates code from
[`examples/specs/thermostat.yaml`](examples/specs/thermostat.yaml). The
[example](examples/examples/roundtrip.rs) encodes a few requests, decodes
replies the way a kernel would send them, and shows the errors you get when a
reply doesn't match the spec. It never opens a socket, so it runs on any OS.
The output starts like this:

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

## Crates

- [`netlinker`](netlinker): the runtime that the generated code uses.
- [`netlinker-build`](netlinker-build): the generator, for a build script or a small tool.
- [`netlinker-bench`](netlinker-bench): allocation and instruction counts of the generated code (not published).
- [`netlinker-fixtures`](netlinker-fixtures): the sample family of the tests and the benchmarks (not published).
- [`examples`](examples): a runnable round trip through a small `thermostat` family (not published).

## Development

`cargo nt` runs the tests and `cargo ci-clippy` the lints. `cargo ci-coverage`
runs the tests with line and region coverage (doctests aren't measured).
[`.github/workflows/rust.yml`](.github/workflows/rust.yml) has every CI gate.
[`.github/workflows/bench.yml`](.github/workflows/bench.yml) runs the bench's
`counts` command once per count feature, and the history of those counts is
public on [Bencher](https://bencher.dev/perf/netlinker).

## License

MIT, see [LICENSE](LICENSE).
