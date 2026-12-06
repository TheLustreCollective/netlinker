# netlinker-c

Generates C code for generic netlink families from their YNL specs
(`Documentation/netlink/specs/*.yaml` in the Linux tree), in the form that the
kernel documents give for the plain `genetlink` level. It reads the spec with
the parser of [`netlinker-build`](https://docs.rs/netlinker-build).

| output | contents |
| --- | --- |
| `Output::Uapi` | the uAPI header: the family name and version macros, each definition, one enum for each attribute set, the command enum |
| `Output::Policy` | one header for a single kernel source: a `static const struct nla_policy` array for each request |
| `Output::Family` | one header for a single kernel source: the policies, the `genl_ops` table and the `genl_family` record |
| `Output::User` | the libnl3 user header: reply structs and parsers, request structs and put functions, a call for each `do` and `dump` |
| `Builder::runtime` | the libnl3 runtime header that each user header includes; it has no spec |

Each output starts with the SPDX line of the spec and a line that names the
spec. The policy header has no operation table, and the table of the family
header is a `struct genl_ops` array, so neither needs the `genl_split_ops`
type of Linux 6.2. `NLA_UINT`, `NLA_SINT` and
`NLA_POLICY_MASK` are newer than some kernels: a spec that uses `uint`,
`sint` or `flags-mask` in a request needs a kernel that has them.

## Why not the kernel generator

The Linux tree already has a generator for these specs,
`tools/net/ynl/pyynl/ynl_gen_c.py`, and code in that tree should use it. This
crate exists for two reasons.

The main reason is streaming. A dump can run to many thousands of messages. The
kernel generator's user library reads the whole dump and hands the caller one
list, so the caller's memory grows with the reply. The C readers from this
crate call a function for each message as it arrives. Memory use stays flat,
and the caller can stop at any message.

The other reason is older kernels. Out-of-tree kernel code has to compile
against a range of kernel versions. For a plain `genetlink` spec the kernel
generator writes `struct genl_split_ops`, which Linux 6.2 added. This crate
writes a `genl_ops` table, and it can put an `#ifdef` guard around the fields
that older kernels lack.

The spec format is the kernel's, with nothing added, so the same spec works
with both generators.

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

## The kernel family header

The family header holds the text of the policy header, then a `static`
declaration of `<family>_nl_family`, a prototype for each handler, the table
`static const struct genl_ops <family>_nl_ops[]` and the record
`static struct genl_family <family>_nl_family`. The command list, the flags
and the family name of the record come from the spec, so they cannot differ
from it. It includes `<net/genetlink.h>`, `<net/netlink.h>`, the uAPI header
and each path of `kernel-family.headers`, in spec order.

Each operation with a `do` or a `dump` has one entry. Its handlers have fixed
names: `<family>_nl_<op>_doit` and `<family>_nl_<op>_dumpit`. `pre` and `post`
of a `dump` name its `.start` and `.done` functions. The header gives them no
prototype, so the hand-written file declares each `.start` and `.done` function
before it includes this header. A header in `kernel-family.headers` is one way
to do this. `flags` gives `.flags` (`GENL_ADMIN_PERM`, `GENL_UNS_ADMIN_PERM`)
and `dont-validate` gives `.validate` (`GENL_DONT_VALIDATE_STRICT`,
`GENL_DONT_VALIDATE_DUMP`, `GENL_DONT_VALIDATE_DUMP_STRICT`). The record has
`.name` and `.version` from the uAPI macros, `.module = THIS_MODULE`, `.ops`,
`.n_ops` and `.resv_start_op`, the count of the command enum.

The table has no policy for each operation: the handler parses its request
with the policy of the header. So a `dump` with request attributes must have
`dump` in `dont-validate`; else it is an error.

| setting | CLI | effect |
| --- | --- | --- |
| `validate_guard("<MACRO>")` | `--validate-guard <MACRO>` | `.validate` is inside `#ifdef <MACRO>` |
| `resv_start_op_guard("<MACRO>")` | `--resv-start-op-guard <MACRO>` | `.resv_start_op` is inside `#ifdef <MACRO>` |
| `parallel_ops(true)` | `--parallel-ops` | the record has `.parallel_ops = true` |
| `netnsok(true)` | `--netnsok` | the record has `.netnsok = true`, so the family answers in each network namespace |

With no guard, the field has no `#ifdef`. A guard is a C identifier.

The family header refuses, with an error that names the place: `pre` or `post`
on a `do`, `config-cond`, `kernel-family.sock-priv`, an operation with `notify`
or `event`, `mcgrp`, `mcast-groups`, and a spec with no `do` or `dump`. The
other outputs accept these keys. A `pre` or `post` name that is equal to a name
that the family header defines (its include guard, a policy, the record, the
table or a handler) is an error that names both places; several operations can
share one `pre` or `post` function. The check also takes the family name and
version macros, which the record uses, and each constant of the attribute set
enums and of the command enum of the uAPI header, and each other name of that
header (its include guard and each constant of a definition) when the
generator can write that header; an enum tag is not checked, because C keeps
tags apart from functions. A macro of a kernel header, for example `current`
or `NULL`, is not checked.

The hand-written kernel file still does this:

- fills each reply;
- parses each request with the generated policy;
- defines each handler and each `pre` and `post` function;
- registers and unregisters `<family>_nl_family`.

## The user header

The user header is for a program that uses the family through libnl3, 3.5 or
later. It includes the libnl3 headers, the uAPI header and the runtime header.
`runtime_header("<path>")` gives the include path of the runtime header
(default `netlinker.h`). Each name starts with `<family>_nl_`.

A reply set, and each set that it nests, gets `struct <family>_nl_<set>` and
`<family>_nl_<set>_parse`. The struct has a field and a bit of `present` for
each attribute. A scalar has its C type; `uint` and `sint` are 64 bits. A flag
has only its bit. A string is a `const char *`, a binary value is a
`struct netlinker_binary` (pointer and length), and a nest is a
`const struct nlattr *` that `<family>_nl_<set>_parse_nest` reads. A
`multi-attr` attribute is a `struct netlinker_cursor`:
`<family>_nl_<set>_<attribute>_next` gives the next instance and returns 1, or
0 at the end.

A `do` or `dump` request with attributes gets
`struct <family>_nl_<op>_<mode>_req` and `<family>_nl_<op>_<mode>_put`, which
returns 0 or `-EMSGSIZE`. The struct has the same `present` bits. A string is a
`const char *`, a binary value is a pointer and a length, a `multi-attr`
attribute is a pointer and a count, and a nest points to
`struct <family>_nl_<set>_req`. A nest has `NLA_F_NESTED`.

Each mode of an operation gets one call:

```c
typedef int <family>_nl_<op>_fn(const struct <family>_nl_<set> *x, void *arg);

int <family>_nl_<op>_dump(struct netlinker_sock *s, int family,
                          const struct <family>_nl_<op>_dump_req *req,
                          <family>_nl_<op>_fn *fn, void *arg,
                          struct netlinker_error *e);
```

`<family>_nl_<op>_do` has the same form. `req` is not there when the request
has no attributes. `fn` and `arg` are not there when the reply has no
attributes. A call returns 0 or a negative errno:

- The call parses each reply message into a struct on the stack and gives it
  to `fn` at once. It allocates nothing for each message, so memory stays
  flat for a dump of any size.
- A string, a binary value, a nest and a cursor point into the message. They
  are valid until `fn` returns. Copy a value to keep it.
- `fn` returns 0 to go on. Another value stops the request, and the call
  returns that value. A stop, or an error before the end, closes the socket,
  because the rest of the reply can still wait in it. The next call on the
  same `struct netlinker_sock` opens a new socket.
- When the kernel marks a dump as interrupted, `fn` gets each message, then
  the call returns `-EINTR`. Run the dump again for a consistent view.
- The parse is strict. An attribute that the set does not have, a wrong
  length, a string with no NUL, or a value outside the checks of the spec
  gives `-EPROTO`. `pad` and `unused` attributes are skipped. When an
  attribute that is not `multi-attr` comes twice, the last one is kept. The
  command byte of a reply is not checked.
- On an error from the kernel, `e->code` is the error, `e->text` is the
  extended ack message (`e->cut` when it did not fit), and `e->offset` is the
  offset of the bad attribute when `e->has_offset` is set.

For a family `tiny` with a `get` dump that replies with the set `tiny`:

```c
static int show(const struct tiny_nl_tiny *x, void *arg)
{
	if (x->present.id)
		printf("%u\n", x->id);

	return 0;
}

struct netlinker_sock s = { NULL, NULL };
struct netlinker_error e;
int family = netlinker_family(&s, TINY_FAMILY_NAME);
int err = family < 0 ? family : tiny_nl_get_dump(&s, family, show, NULL, &e);

netlinker_close(&s);
```

The user header refuses, with an error that names the place: `mcast-groups`,
an operation with `notify`, `event` or `mcgrp`, an attribute with `sub-type`,
a `multi-attr` flag, a nest with no `nested-attributes` in a request, and a
reply set with no attribute other than `pad` and `unused`. A field name is
the attribute name with `_` for `-`; a field name that is a keyword of C or
`present` is an error. `runtime_header` follows the rule of `uapi-header`.

## The runtime header

`runtime()` gives the runtime header, `write_runtime` writes it and
`check_runtime` compares it with a file. It has no spec and no family: one copy
serves each user header of a program. It holds `struct netlinker_sock` (a zero
value is closed, `netlinker_close` frees it), `struct netlinker_error`,
`netlinker_family`, which gives the id of a family name, the request loop and
the attribute helpers. It turns on extended acks, and the sequence and port
checks of libnl3 stay on. It uses only API that libnl3 3.5 has. Link with
`libnl-3` and `libnl-genl-3` (`pkg-config --libs libnl-genl-3.0`).

## Input

Only the plain `genetlink` level is accepted. Each of these is an error that
names its place: another `protocol`, a key that the plain schema does not have
(for example `version`, `attr-cnt-name`, `attr-max-name`, `max-by-define`,
`unterminated-ok`, `c-family-name`), and an explicit `value` of an attribute or
an operation that makes a gap or a 0. The values stop at 16383 for an attribute
and at 65535 for an operation, so an entry after the largest value is an error.
A generic netlink message holds the command in one byte, so a command number
above 255 is an error of each output; the family header takes 254 operations at
most, because its `.resv_start_op`, the count of the commands, is one byte too.
The kernel keeps the family name in 16 bytes with its end mark, so a `name`
above 15 bytes is an error of each output. A name that occurs more than once in
one list of the spec is an error (an attribute set, an attribute of a set, an
operation, a definition, an entry of a definition, a multicast group), and so
are two different names that give one C name: for example the entries `foo-bar`
and `foo_bar`, or an entry `max` in an enum with `render-max`. Two attributes
of one policy array that give one C name are an error of the policy and the
family header too, because the array would hold two rules for one slot. A `do`
or `dump` request that names one attribute more than one time is an error of
the policy and the family header; a reply can name an attribute again. A
request with only `pad` and `unused` attributes is an error of the same
headers, because its policy is empty; so is a set that a request nests when it
has no attribute other than `pad` and `unused`. The policy and the family
header also check each attribute set enum and the command enum of the uAPI
header, used by a request or not: an error of these enums is an error of these
headers, for example `async-prefix`, and so is a C name that two of their
members, maxes or counts share, because a shared name gives a wrong bound: for
example an attribute or an operation `max`, or two sets with one `name-prefix`.
Apart from these enums, the policy header checks only its own names (its
include guard and each policy array) and each definition that a check of an
attribute names (the flags definition of a `flags-mask`, the constant of a
bound), so a policy-only run gives no other error of the uAPI header; a name
that both headers define is not found. An enum tag of the uAPI header or a
`pre` or `post` name of the family header that is a keyword of C (C99 to C23)
or of GNU C (`asm`), for example `enum-name: int` or `pre: while`, is an error;
C is case-sensitive, so `INT` or `int-x` is not a keyword. A C name that starts
with text of the spec is an error when it starts with `_`, because C keeps
these names at file scope (`_Bool`, `__func__`, `_walk`): for example
`pre: _walk`, `enum-name: _Commands`, `name-prefix: _x-`, or the family `_x`,
which starts many C names; the error names one of them. The include guards and
the `__<PREFIX>MAX` counts start with fixed text of the generator and keep the
kernel form. The generator checks each C name that it writes in its final
spelling; each other C name has a fixed part or is upper case, so it is never a
keyword. An enum value and the count after the last entry must fit a C `int`.
Some plain keys are not supported yet and are an error: `async-prefix`,
`async-enum`, a definition with `header` or a `scope` other than `uapi`, and
`indexed-array` or `nest-type-value` in a policy.

Text of the spec that goes into C must stay in its place. `uapi-header` is a
plain relative path of letters, digits and `. / _ -`, the SPDX line has only
the marks of an SPDX expression (letters, digits, spaces and `. - + : ( )`), a
string `const` and the path of the spec have no control character, and a `doc`
has no control character other than white space; each other value is an error.
A `pre` or `post` name is a C identifier, and each path of
`kernel-family.headers` follows the rule of `uapi-header`. A string `const`
gets a backslash before each `"`, `\` and `?`, so that no trigraph can form in
it. A `doc` string and the path of the spec go into a comment with a space in
each comment mark (`/ *`, `* /`).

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
netlinker-c specs/tiny.yaml --family tiny_nl_family.h --resv-start-op-guard HAVE_RESV_START_OP
netlinker-c specs/tiny.yaml --user tiny.h --runtime-header netlinker.h
netlinker-c --runtime netlinker.h
```

`--check` writes nothing. It names each file that differs and exits 1. An error
exits 2. `--kernel-doc`, `--licence <SPDX>` and the settings of the family
header are the options above; `--check` uses them too. A setting of the family
header needs `--family`; without it the tool stops with a usage error.
`--kernel-doc` needs `--uapi` in the same way, and `--runtime-header` needs
`--user`. `--runtime` needs no spec.

## Tests need a C compiler

The tests of this crate compile the generated headers. They need `cc` and
`clang` on the `PATH`; a test fails, and names the program, when one of them is
missing. One property test writes arbitrary specs and compiles each output with
`clang` under `-std=c99`, `-std=gnu11` and `-std=c23`.

The tests of the runtime and the user header compile against stub headers on
each platform. The ignored tests in `tests/linux.rs` build the generated code
with the real libnl3, so they need Linux, libnl3 and `pkg-config`. One of them
asks the kernel for its generic netlink families. Run them with
`cargo nextest run -p netlinker-c --run-ignored only`.
