# netlinker-c

Generates C code for generic netlink families from their YNL specs
(`Documentation/netlink/specs/*.yaml` in the Linux tree), in the form that the
kernel documents give for the plain `genetlink` level. It reads the spec with
the parser of [`netlinker-build`](https://docs.rs/netlinker-build).

| output | contents |
| --- | --- |
| `Output::Uapi` | the uAPI header: the family name and version macros, each definition, one enum for each attribute set, the command enum |
| `Output::Policy` | one header for a single kernel source: a `static const struct nla_policy` array for each request |

Each output starts with the SPDX line of the spec and a line that names the
spec. The policy header has no operation table, so it does not need the
`genl_split_ops` type of Linux 6.2. `NLA_UINT`, `NLA_SINT` and
`NLA_POLICY_MASK` are newer than some kernels: a spec that uses `uint`,
`sint` or `flags-mask` in a request needs a kernel that has them.

## The uAPI header

The names follow the kernel rules: `<FAMILY>_FAMILY_NAME`,
`<FAMILY>_FAMILY_VERSION` (always 1), `<FAMILY>_<CONST>` for a constant,
`enum <family>_<enum>` with `<FAMILY>_<ENUM>_<ENTRY>` for an enum or flags,
`<FAMILY>_A_<SET>_<ATTRIBUTE>` for an attribute (`<FAMILY>_A_` when the set
has the name of the family) and `<FAMILY>_CMD_<OPERATION>` for a command.
`name-prefix` replaces the prefix and `enum-name` names the enum of a set or
of the commands. Each attribute enum and the command enum end with
`__<PREFIX>MAX` and `<PREFIX>MAX = (__<PREFIX>MAX - 1)`; an enum definition
has them when it sets `render-max`. A subset is not written: its attributes
keep the names of the first set of its `subset-of` chain. `uapi-header` gives
the path that the include guard and the policy header use (default
`linux/<family>.h`).

`kernel_doc(true)` adds a kernel-doc comment, from the `doc` keys, to each
enum that has a name. It is off by default.

## The kernel policy

For each `do` and `dump` with request attributes, one array sized by the max
of the attribute set of the operation. It is `<family>_<op>_nl_policy`, or
`<family>_<op>_do_nl_policy` and `<family>_<op>_dump_nl_policy` when both
modes have a request. A nest takes `<family>_<set>_nl_policy`, the policy of
its set, which comes first. A `multi-attr` attribute has the entry of one
instance: the kernel checks each instance with it. `pad` and `unused`
attributes get no entry.

| spec | entry |
| --- | --- |
| `flag` | `{ .type = NLA_FLAG, }` |
| `u8` … `s64`, `uint`, `sint` | `{ .type = NLA_U8, }` … `NLA_S64`, `NLA_UINT`, `NLA_SINT` |
| `u16` or `u32` with `byte-order: big-endian` | `NLA_BE16`, `NLA_BE32` |
| `string` | `{ .type = NLA_NUL_STRING, }`, with `.len` for `max-len` |
| `binary` | `{ .type = NLA_BINARY, }`, with `.len` for `max-len` |
| `nest` | `NLA_POLICY_NESTED(<policy of the set>)` |
| `min`, `max`, both | `NLA_POLICY_MIN`, `NLA_POLICY_MAX`, `NLA_POLICY_RANGE` |
| `flags-mask` | `NLA_POLICY_MASK` with the bits of the flags |
| `min-len`, `exact-len` | `NLA_POLICY_MIN_LEN`, `NLA_POLICY_EXACT_LEN` |
| `min-len` and `max-len` | `NLA_POLICY_RANGE(NLA_BINARY, …)` |

A check value is an integer or the name of a constant. It must fit the `s16`
fields of the policy (0 to 32767 for an unsigned type and a length).

## Input

Only the plain `genetlink` level is accepted. Each of these is an error that
names its place: another `protocol`, a key that the plain schema does not have
(for example `version`, `attr-cnt-name`, `attr-max-name`, `max-by-define`,
`unterminated-ok`, `c-family-name`), and an explicit `value` of an attribute or
an operation that makes a gap or a 0. The values stop at 16383 for an attribute
and at 65535 for an operation, so an entry after the largest value is an error.
A name that occurs more than once in one list of the spec is an error (an
attribute set, an attribute of a set, an operation, a definition, an entry of a
definition, a multicast group), and so are two different names that give one C
name: for example the entries `foo-bar` and `foo_bar`, or an entry `max`
in an enum with `render-max`. The policy header checks only its own names (its
include guard and each policy array), so a policy-only run gives no error of
the uAPI header; a name that both headers define is not found. An enum tag that is a
keyword of C (C99 to C23), for example `enum-name: int`, is an error; C is
case-sensitive, so `INT` or `int-x` is not a keyword. An enum value
and the count after the last entry must fit a C `int`. Some plain keys are not
supported yet and are an error: `async-prefix`, `async-enum`, a definition with
`header` or a `scope` other than `uapi`, and `indexed-array` or
`nest-type-value` in a policy.

Text of the spec that goes into C must stay in its place. `uapi-header` is a
plain relative path of letters, digits and `. / _ -`, the SPDX line has only
the marks of an SPDX expression (letters, digits, spaces and `. - + : ( )`),
and a string `const` and the path of the spec have no control character; each
other value is an error. A string `const` gets a backslash before each `"`, `\`
and `?`, so that no trigraph can form in it. A `doc` string and the path of the
spec go into a comment with a space in each comment mark (`/ *`, `* /`).

`licence("<SPDX>")` makes the first line of the spec,
`# SPDX-License-Identifier: <SPDX>`, a requirement.

## In Rust

```rust
use netlinker_c::{Output, Source, configure};

let spec = "# SPDX-License-Identifier: MIT
name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }
";

let source = Source::parse("tiny.yaml", spec)?;
let policy = configure().licence("MIT").generate(&source, Output::Policy)?;

assert!(policy.contains("[TINY_A_ID] = { .type = NLA_U32, },"));
# Ok::<(), netlinker_c::Error>(())
```

`write` writes an output to a file. `check` compares a committed file with the
generator and gives the first line that differs, so a test can keep the file
fresh.

## On the command line

With the `cli` feature, the `netlinker-c` binary needs no Rust code of your
own:

```sh
cargo install netlinker-c --features cli
netlinker-c specs/tiny.yaml --uapi include/uapi/linux/tiny.h --policy tiny_nl_policy.h
netlinker-c specs/tiny.yaml --uapi include/uapi/linux/tiny.h --policy tiny_nl_policy.h --check
```

`--check` writes nothing. It names each file that differs and exits 1. An
error exits 2. `--kernel-doc` and `--licence <SPDX>` are the options above.
