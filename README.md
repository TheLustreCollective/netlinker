# netlinker

[![docs.rs: netlinker](https://img.shields.io/docsrs/netlinker?label=docs.rs%20netlinker)](https://docs.rs/netlinker)
[![docs.rs: netlinker-build](https://img.shields.io/docsrs/netlinker-build?label=docs.rs%20netlinker-build)](https://docs.rs/netlinker-build)
[![docs.rs: netlinker-c](https://img.shields.io/docsrs/netlinker-c?label=docs.rs%20netlinker-c)](https://docs.rs/netlinker-c)

[![crates.io: netlinker](https://img.shields.io/crates/v/netlinker.svg?label=netlinker)](https://crates.io/crates/netlinker)
[![crates.io: netlinker-build](https://img.shields.io/crates/v/netlinker-build.svg?label=netlinker-build)](https://crates.io/crates/netlinker-build)
[![crates.io: netlinker-c](https://img.shields.io/crates/v/netlinker-c.svg?label=netlinker-c)](https://crates.io/crates/netlinker-c)

[![codecov](https://codecov.io/gh/TheLustreCollective/netlinker/graph/badge.svg)](https://codecov.io/gh/TheLustreCollective/netlinker)
[![Bencher](https://api.bencher.dev/v0/projects/netlinker/badge?branch=main)](https://bencher.dev/perf/netlinker)

[YNL](https://docs.kernel.org/userspace-api/netlink/specs.html) generic Netlink specifications -> Rust and C codegen

## Try it

```sh
cargo run --example client
cargo run --example roundtrip
cargo run --example families # Requires Linux with compatible Netlink
```

## Workspace crates

- [`netlinker`](netlinker): runtime library used by generated Rust code, with optional Linux socket transport and session record/replay.
- [`netlinker-build`](netlinker-build): Rust code generator, meant for a `build.rs` or a standalone codegen tool.
- [`netlinker-c`](netlinker-c): C generator for uAPI headers, kernel policies and `genl_family` glue, and streaming libnl3 user-space clients (library + CLI).
- [`netlinker-bench`](netlinker-bench): allocation and instruction-count benchmarks for generated decoders.
- [`netlinker-fixtures`](netlinker-fixtures): sample family shared by tests and benchmarks.
- [`examples`](examples): runnable `thermostat`, `nlctrl`, and capture examples.

## C code generation

`netlinker-c` generates C headers from a YNL spec so your kernel module,
C tools, and Rust client all agree on the exact same numbers.

If you're working in a C repo, you can install the CLI and commit the generated headers directly:

```sh
cargo install netlinker-c --features cli
netlinker-c specs/x.yaml --uapi include/uapi/linux/x.h --policy x_nl_policy.h
netlinker-c specs/x.yaml --uapi include/uapi/linux/x.h --policy x_nl_policy.h --check
```

Passing `--check` exits 1 if any committed header is out of date. It also
generates kernel `genl_family` boilerplate (`--family`) and streaming libnl3
clients (`--user` and `--runtime`). Only the plain `genetlink` protocol level is
supported; see [`netlinker-c/README.md`](netlinker-c/README.md) for the details.

## Install

`https://downloads.lustre.software` has signed package repositories of the
`netlinker-c` CLI for x86_64 and aarch64. Run the commands as root. The signing
key has the fingerprint `3FA5 C87B B5CA 3834 A859  380D F018 043F 7DB3 773F`.

Rocky Linux 9 and 10: dnf checks the signature of the repository metadata. The
packages themselves have no signature, so `gpgcheck=0`: the signed metadata
holds the SHA-256 of each package, and dnf checks it.

```sh dnf
cat > /etc/yum.repos.d/netlinker.repo <<'EOF'
[netlinker]
name=netlinker
baseurl=https://downloads.lustre.software/rpm/netlinker-rocky-$releasever
gpgkey=https://downloads.lustre.software/rpm/netlinker-rocky-$releasever/repodata/repomd.xml.key
repo_gpgcheck=1
gpgcheck=0
EOF
dnf install netlinker-c
```

Ubuntu 24.04 and 26.04, Debian 13: apt checks the signature of the repository
metadata, and the SHA-256 of each package in it.

```sh apt
. /etc/os-release
repository=https://downloads.lustre.software/deb/netlinker-$ID-${VERSION_ID%%.*}
curl --fail --silent --show-error --location --output /etc/apt/keyrings/netlinker.asc "$repository/pubkey.gpg"
echo "deb [signed-by=/etc/apt/keyrings/netlinker.asc] $repository $VERSION_CODENAME main" > /etc/apt/sources.list.d/netlinker.list
apt-get update
apt-get install netlinker-c
```

Each GitHub release of `netlinker` has the same `.rpm` and `.deb` files attached,
with their `SHA256SUMS` and a build provenance attestation (`gh attestation verify`).

[`.github/workflows/install.yml`](.github/workflows/install.yml) runs the two
blocks above as they are written here, on each distribution and architecture.

## Development

Useful aliases (configured in [`.cargo/config.toml`](.cargo/config.toml)):

- `cargo nt`: run the test suite with nextest.
- `cargo ci-clippy`: run clippy with the CI flags.
- `cargo ci-coverage`: run tests with line/region coverage (doctests excluded).

PRs are gated by `codecov.yml` (90% coverage on changed lines, at most a 1%
drop overall). On Linux, running `cargo ci-coverage --lcov --output-path lcov.info`
followed by `cargo crap --lcov lcov.info --workspace` checks function CRAP
scores against the ceiling of 30 in [`.cargo-crap.toml`](.cargo-crap.toml).
See [`.github/workflows/rust.yml`](.github/workflows/rust.yml) for the full set
of CI checks.

[`.github/workflows/bench.yml`](.github/workflows/bench.yml) tracks allocation
and instruction counts via [Bencher](https://bencher.dev/perf/netlinker). It
runs the benchmark's `counts` subcommand in two builds (with and without the
`replay` feature) because enabling `replay` changes the `Error` enum layout and
affects the numbers for the non-replay paths.

When a count moves, open the `flamegraph` artifact of the Bench run: one SVG for each benchmark,
with its folded stacks beside it. The width of a frame is the instructions of that function and
its callees in the measured run; open the SVG in a browser to zoom in on a frame or search for a name.

Coverage-guided fuzz targets for the readers, the writers and the generators
live in [`fuzz/`](fuzz/README.md);
[`.github/workflows/fuzz.yml`](.github/workflows/fuzz.yml) runs them on each PR
and each night.

We also run `slopguard scan --no-ai .` (configured in
[`slopguard.toml`](slopguard.toml)) as an advisory check in CI.

## License

MIT, see [LICENSE](LICENSE).
