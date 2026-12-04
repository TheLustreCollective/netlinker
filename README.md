# netlinker

[![codecov](https://codecov.io/gh/TheLustreCollective/netlinker/graph/badge.svg)](https://codecov.io/gh/TheLustreCollective/netlinker)

Rust code generation for generic netlink families from their YNL specs
(the kernel format of `Documentation/netlink/specs/*.yaml`).

## Try it

```sh
cargo run --example roundtrip
```

[`examples/build.rs`](examples/build.rs) generates the code of
[`examples/specs/thermostat.yaml`](examples/specs/thermostat.yaml); the
[example](examples/examples/roundtrip.rs) encodes requests, decodes the
replies that a kernel would send, and shows the errors of a reply that does
not agree with the spec. No socket is used, so it runs on each OS. The first
lines of its output:

```text
Family `thermostat`, version 1

1. Encode requests
ZoneDoRequest: command 1 of `thermostat`, reply `Zone<'_>`, 8 bytes
    08000100 01000000
ZoneDumpRequest: command 1 of `thermostat`, reply `Zone<'_>`, 0 bytes
ZoneSetRequest: command 2 of `thermostat`, reply `()`, 24 bytes
    08000100 01000000 05000300 02000000
    08000400 d7000000
```

## Crates

- [`netlinker`](netlinker): the runtime that the generated code uses.
- [`netlinker-build`](netlinker-build): the generator, for a build script or a small tool.
- [`netlinker-bench`](netlinker-bench): allocation and instruction counts of the generated code (not published).
- [`netlinker-fixtures`](netlinker-fixtures): the sample family of the tests and the benchmarks (not published).
- [`examples`](examples): a runnable round trip through a small `thermostat` family (not published).

`cargo nt` runs the tests, `cargo ci-clippy` the lints,
`cargo ci-coverage` the tests with line and region coverage (doctests are not measured);
[`.github/workflows/rust.yml`](.github/workflows/rust.yml) lists each gate;
[`.github/workflows/bench.yml`](.github/workflows/bench.yml) runs the `counts` command of the bench with each count feature.
The history of the counts is on the public Bencher page of the project [`netlinker`](https://bencher.dev/perf/netlinker).

## License

MIT, see [LICENSE](LICENSE).
