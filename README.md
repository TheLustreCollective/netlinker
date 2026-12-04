# netlinker

[![codecov](https://codecov.io/gh/TheLustreCollective/netlinker/graph/badge.svg)](https://codecov.io/gh/TheLustreCollective/netlinker)

Rust code generation for generic netlink families from their YNL specs
(the kernel format of `Documentation/netlink/specs/*.yaml`).

- [`netlinker`](netlinker): the runtime that the generated code uses.
- [`netlinker-build`](netlinker-build): the generator, for a build script or a small tool.
- [`netlinker-bench`](netlinker-bench): allocation counts of the generated code (not published).
- [`netlinker-fixtures`](netlinker-fixtures): the sample family of the tests and the benchmarks (not published).

`cargo nt` runs the tests, `cargo ci-clippy` the lints,
`cargo ci-coverage` the tests with line and region coverage (doctests are not measured);
[`.github/workflows/rust.yml`](.github/workflows/rust.yml) lists each gate.

## License

MIT, see [LICENSE](LICENSE).
