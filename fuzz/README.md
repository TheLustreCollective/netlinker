# Fuzzing

Coverage-guided fuzz targets for `netlinker`, `netlinker-build` and
`netlinker-c`, run with [`cargo fuzz`](https://github.com/rust-fuzz/cargo-fuzz)
(libFuzzer). This directory is a workspace of its own with its own lock file
and a pinned nightly in [`rust-toolchain.toml`](rust-toolchain.toml), so the
published crates and their checks do not change. The C targets link libnl3
through `pkg-config`; where it is missing (macOS), a stand-in of the libnl
calls of the runtime header, [`c/standin.c`](c/standin.c), takes its place.

## Targets

| Target          | What it holds                                                                                                                                         |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `wire`          | Datagrams through each reply path of the client (family lookup, call, dump, typed dump): no panic, an end, and no allocation sized by a length field. |
| `readers`       | The generated readers of each fixture family give a record or a typed error.                                                                          |
| `reply_diff`    | The Rust reader and the C `_parse` of a `stock` reply agree: both accept with one canonical text, or both refuse.                                    |
| `request_diff`  | The Rust writer and the C `_put` of a `reader` request put the same bytes, and the C `_size` is at least what C puts.                                 |
| `round_trip`    | A `stock` or `reader` reply record that the Rust writer puts, the Rust reader reads back as the same record.                                          |
| `spec_text`     | Spec text into the Rust generator and each C generator gives code or a typed error.                                                                   |
| `settings_text` | Settings text next to a spec of the repository into both generators gives code or a typed error.                                                     |

[`tests/differences.rs`](tests/differences.rs) pins what each side does with
the inputs on which the Rust and the C side differ or differed.

## Run a target

From this directory:

```sh
cargo fuzz run -O reply_diff corpus/reply_diff seeds/reply_diff regressions/reply_diff
```

The first directory takes the new inputs; it stays out of git. The text
targets take the dictionary: add `-- -dict=dict/yaml.dict`. `settings_text`
writes the generated code to stdout: add `-close_fd_mask=1`.
`cargo run --bin seeds` writes [`seeds/`](seeds) again from the records, specs
and settings of the repository.

## Add a regression input

Minimize the input that failed, and put it in `regressions/<target>/` under a
name that says what it holds:

```sh
cargo fuzz tmin -O reply_diff artifacts/reply_diff/crash-<hash>
cp artifacts/reply_diff/minimized-from-<hash> regressions/reply_diff/<name>
```

Each run replays the seeds and the regression inputs first. Add a normal test
in the crate that has the bug as well.

## Read a failure

libFuzzer prints the panic message and writes the input to
`artifacts/<target>/`. In CI, the `fuzz-<target>` artifact holds that input and
the log. Run the input again with:

```sh
cargo fuzz run -O <target> artifacts/<target>/crash-<hash>
```

A panic in `reply_diff` or `request_diff` prints the two sides: for replies,
the canonical text of each reader (`name=value;` in attribute order, strings as
`s` and hex, binaries as `b` and hex); for requests, the bytes of each writer.
An allocation panic names the size of the allocation and of the input.

## Where the two reply readers may differ

`reply_diff` accepts three differences between the Rust and the C reader, and
panics on every other one:

- The C reader reads a set, not an operation. It leaves to its caller the
  checks for a missing attribute, a repeated attribute, a refused value and an
  unknown kind. The Rust reader makes these checks.
- The C reader checks each copy of a repeated attribute and keeps the last
  one. The Rust reader reads the C view, which holds only the last copy. When C
  refuses an earlier copy, the Rust reader of the whole payload must refuse it
  too.
- A C string is bytes, so the C reader takes text that is not UTF-8. The Rust
  reader refuses it. `fuzz/tests/differences.rs` pins this difference.
