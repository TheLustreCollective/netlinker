# netlinker-c

Generates C code for Linux generic netlink families from YNL specs
(`Documentation/netlink/specs/*.yaml` in the Linux kernel tree), targeting the
plain `genetlink` protocol level.

It uses the spec parser from [`netlinker-build`](https://docs.rs/netlinker-build).

| Output             | What it generates                                                                                               |
| ------------------ | --------------------------------------------------------------------------------------------------------------- |
| `Output::Uapi`     | uAPI header: family name/version macros, constants and enums, attribute set enums, and command enum             |
| `Output::Policy`   | Single-TU kernel header with a `static const struct nla_policy` array and a request reader for each request     |
| `Output::Family`   | Single-TU kernel header with the policies, request readers, operation table, and `genl_family` struct           |
| `Output::Reply`    | Kernel header with a record and a put function for each reply, so that a handler fills a struct, not attributes |
| `Output::User`     | libnl3 user-space header: reply structs/parsers, request structs/serializers, and `do`/`dump` call wrappers     |
| `Builder::runtime` | Shared libnl3 runtime header included by generated user headers (no spec needed)                                |

Every generated file starts with the spec's SPDX line and a comment naming the
source spec. `Policy` emits no op table at all. `Family` emits
`struct genl_ops` by default, and Linux 6.2's `struct genl_split_ops` with a
policy for each request when `split_ops` is set (see
[Split operation table](#split-operation-table)).

Note that `NLA_UINT`, `NLA_SINT`, and `NLA_POLICY_MASK` are newer kernel additions,
so specs using `uint`, `sint`, `flags-mask`, or an `enum:` that names `flags`
in requests still require a kernel that supports them.

## Why not use the kernel's generator?

The Linux tree ships `tools/net/ynl/pyynl/ynl_gen_c.py`, and in-tree kernel
code should use it. `netlinker-c` exists for two reasons:

1. **Streaming dumps.** A netlink dump can return thousands of messages. The
   kernel generator's user library buffers the whole dump into a single list,
   so memory usage scales with the reply size. `netlinker-c` invokes a callback
   for each message as it arrives, keeping memory flat and letting callers stop
   early.
2. **Older kernels.** Out-of-tree kernel modules usually have to compile
   against a spread of kernel versions. For plain `genetlink` specs, the kernel
   generator emits `struct genl_split_ops` (added in Linux 6.2). `netlinker-c`
   emits a `struct genl_ops` table and can wrap newer struct fields in `#ifdef`
   guards. It can also emit the split table, alone or behind an `#ifdef` with
   the `genl_ops` table as the other branch.

The input format is standard upstream YNL with no extra keys, so the same spec
works with both generators.

## uAPI header

Generated symbols follow the kernel's naming conventions:

- Family macros: `<FAMILY>_FAMILY_NAME` and `<FAMILY>_FAMILY_VERSION` (always `1`)
- Constants: `<FAMILY>_<CONST>`
- Enums and flags: `enum <family>_<enum>` with `<FAMILY>_<ENUM>_<ENTRY>`
- Attributes: `<FAMILY>_A_<SET>_<ATTRIBUTE>` (or `<FAMILY>_A_<ATTRIBUTE>` when
  the set shares the family's name)
- Commands: `<FAMILY>_CMD_<OPERATION>`

`name-prefix` overrides the prefix, and `enum-name` names a set's or command
list's enum. Attribute enums and the command enum end with `__<PREFIX>MAX` and
`<PREFIX>MAX = (__<PREFIX>MAX - 1)`; enum definitions include them when
`render-max` is set. Subsets aren't emitted separately; their attributes keep
the names from the root set of their `subset-of` chain. `uapi-header` controls
the include path used for the include guard and `#include` directives (default:
`linux/<family>.h`).

Passing `kernel_doc(true)` adds kernel-doc comments from `doc` fields to named
enums (default: `false`).

## Kernel policy header

Each `do` or `dump` operation with request attributes gets a
`static const struct nla_policy` array sized to its attribute set's max value:
`<family>_<op>_nl_policy`, or `<family>_<op>_do_nl_policy` and
`<family>_<op>_dump_nl_policy` when both modes take attributes. Nested sets get
`<family>_<set>_nl_policy` emitted ahead of their callers. A `multi-attr`
attribute gets a single-instance entry (the kernel validates every instance
against it). `pad` and `unused` attributes are skipped.

The policy header includes `<net/genetlink.h>`, `<net/netlink.h>` and the uAPI
header. A kernel tree
includes its uAPI headers as `<uapi/linux/<family>.h>`, so
`kernel_include_prefix("uapi/")` (`--kernel-include-prefix uapi/`) writes that
prefix before the uAPI include of the policy and family headers. The prefix is
joined as written (`uapi` with no slash gives `uapilinux/<family>.h`), the
joined path follows the `uapi-header` path rules, and an empty prefix is an
error. The user header and the include guard of the uAPI header do not use the
prefix.

| Spec type / check                           | Policy entry                                                    |
| ------------------------------------------- | --------------------------------------------------------------- |
| `flag`                                      | `{ .type = NLA_FLAG, }`                                         |
| `u8` .. `s64`, `uint`, `sint`               | `{ .type = NLA_U8, }` .. `NLA_S64`, `NLA_UINT`, `NLA_SINT`      |
| `u16` / `u32` with `byte-order: big-endian` | `NLA_BE16`, `NLA_BE32`                                          |
| `string`                                    | `{ .type = NLA_NUL_STRING, }` (with `.len` if `max-len` is set) |
| `binary`                                    | `{ .type = NLA_BINARY, }` (with `.len` if `max-len` is set)     |
| `nest`                                      | `NLA_POLICY_NESTED(<set policy>)`                               |
| `min`, `max`, or both, inside `s16`         | `NLA_POLICY_MIN`, `NLA_POLICY_MAX`, `NLA_POLICY_RANGE`          |
| `min` or `max` outside `s16`                | `NLA_POLICY_FULL_RANGE` or `NLA_POLICY_FULL_RANGE_SIGNED`       |
| `flags-mask`                                | `NLA_POLICY_MASK` using the flags bits                          |
| `min-len`, `exact-len`                      | `NLA_POLICY_MIN_LEN`, `NLA_POLICY_EXACT_LEN`                    |
| `min-len` and `max-len`                     | `NLA_POLICY_RANGE(NLA_BINARY, ...)`                             |

`min` and `max` can be integer literals, constant names, or the limit of a
fixed-width type (`u8-min` .. `u64-max`, `s8-min` .. `s64-max`; a constant of
the same name comes first). Each bound must fit the attribute type, and `min`
must not be above `max`. When both bounds fit the policy's `s16` fields, the
entry uses the short macros; a limit is written as the kernel macro, so
`max: u8-max` gives `NLA_POLICY_MAX(NLA_U8, U8_MAX)`. Otherwise the header
writes a `static const struct netlink_range_validation` (or
`netlink_range_validation_signed`) record `<attribute constant>_range` in lower
case before the policies, one for each attribute, and the entry points to it.
This form needs Linux 5.8 or later. A side that the spec does not give is the
limit of the type in the record, because the kernel reads both members. Length
checks take integer literals or constant names and must fit `0..=32767`.

A request attribute that names an `enum` with `enum:` gets the range of its
entries, and one that names `flags` (or sets `enum-as-flags`) gets their mask; a
bound in `checks` comes before the derived one. An enum with a gap between its
values needs `min` or `max` in `checks` on a request attribute.

## Kernel request readers

The policy header and the family header have a reader for each request
policy, after the policies. A reader parses a request into a record, so a
handler reads fields, not attributes. A reader allocates no memory.

| Spec item                          | Record                                                        | Parse function                                                                                           |
| ---------------------------------- | ------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| request of an operation            | `struct <family>_nl_<op>_req`                                 | `int <record>_parse(const struct nlmsghdr *nlh, struct <record> *x, struct netlink_ext_ack *extack)`     |
| `do` and `dump` with attributes    | `struct <family>_nl_<op>_do_req`, `<family>_nl_<op>_dump_req` | one parse function for each                                                                              |
| attribute set that a request nests | `struct <family>_nl_<set>_req`                                | `int <record>_parse_nest(const struct nlattr *nest, struct <record> *x, struct netlink_ext_ack *extack)` |

The record starts with `present`, a struct with one bit for each attribute.
The fields have the C names of their attributes:

| Attribute                | Field                                                        |
| ------------------------ | ------------------------------------------------------------ |
| `u8` to `s64`            | `u8` to `s64`; the enum type when `enum:` names an enum      |
| `uint`, `sint`           | `u64`, `s64`                                                 |
| `byte-order: big-endian` | a host-order value                                           |
| `flag`                   | no field: the present bit is the value                       |
| `string`                 | `const char *`                                               |
| `binary`                 | `struct <family>_nl_bytes { const void *data; u16 len; }`    |
| `nest`                   | `const struct nlattr *`; give it to `_parse_nest` of its set |
| `multi-attr`             | `struct <family>_nl_cursor` (see below)                      |

The parse function of an operation first checks its attributes with
`<family>_nl_strict` (see below), then calls `nlmsg_parse` after
`GENL_HDRLEN` with the policy of the request; `_parse_nest` does the same with
`nla_parse_nested` and the policy of the set. Each returns 0 or the first
error of these calls. On success
the record is complete: a field without its present bit is 0. The
pointers point into the request message, so they are valid while the
message is. The reader checks what the policy checks and no more: a required
attribute is a check of the handler.

A `multi-attr` attribute gets a cursor over its items and a function
`int <record>_<attribute>_next(struct <family>_nl_cursor *c, T *x)`. It
gives 1 and the next item in `*x`, or 0 at the end. `T` is the field type of
one item, as in the table: a `nest` gives `const struct nlattr *`. The
present bit of a list is set when it has an item. The cursor is two plain
values in the request message, so a dump can copy it into `cb->args`, and the
next call of the dump goes on from the same item. This dump reads the
`multi-attr` attribute `tag` of its request in its `pre` function and puts
one reply for each tag. A tag is taken from the cursor only after its reply
fits:

```c
static int intake_get_start(struct netlink_callback *cb)
{
	struct intake_nl_cursor *tags = (void *)cb->args;
	struct intake_nl_get_dump_req req;
	int err;

	BUILD_BUG_ON(sizeof(*tags) > sizeof(cb->args));

	err = intake_nl_get_dump_req_parse(cb->nlh, &req, NULL);

	if (err)
		return err;

	*tags = req.tag;

	return 0;
}

static int intake_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
	struct intake_nl_cursor *tags = (void *)cb->args;
	struct intake_nl_cursor next = *tags;
	u32 tag;

	while (intake_nl_get_dump_req_tag_next(&next, &tag)) {
		if (intake_put_tag(skb, cb, tag))
			break;

		*tags = next;
	}

	return skb->len;
}
```

The readers need Linux 4.12 or later, for the `extack` argument of the parse
calls. A `uint` or `sint` reader needs `nla_get_uint` and `nla_get_sint` of
Linux 6.7.

A reader refuses an unknown attribute on every kernel. Up to Linux 5.1,
`nlmsg_parse` and `nla_parse_nested` skip an attribute that the policy does
not know, so the readers check the attributes themselves before the parse,
with `<family>_nl_strict`. It gives `-EINVAL` and names the attribute in
`extack` for:

- an attribute above the max of its set, or with no entry in the policy of
  the request: `unknown attribute`;
- an attribute with `NLA_F_NESTED` whose policy is not a nest: `nested flag on
  a scalar attribute`;
- a second attribute of one type that is not `multi-attr`: `duplicate
  attribute`, at the second one.

A reader always parses strictly. An operation with
`dont-validate: [strict]`, or `[dump-strict]` for its dump, asks the kernel for
the liberal parse; a reader does not give it, so such an operation reads its
request by hand. A `multi-attr` flag has only its present bit, as a flag has.
The bytes struct has the shape of `struct <family>_nl_binary` of the reply
header but its own name, because each header compiles alone and the family
header includes both.

A reader record, the cursor and the bytes struct have struct tags, and C
keeps struct and enum tags in one namespace: a tag that the uAPI header or
the reply header also has is a generator error with both places.

## Kernel family header

The family header includes everything from the policy header, followed by a
`static` forward declaration of `<family>_nl_family`, handler prototypes,
`static const struct genl_ops <family>_nl_ops[]`, and
`static struct genl_family <family>_nl_family`. It pulls in `<net/genetlink.h>`,
`<net/netlink.h>`, the uAPI header (behind the kernel include prefix, if one
is set), and each header listed in `kernel-family.headers` (in spec order).

With `policy_header("<path>")`, the family header writes `#include <path>`
after the uAPI include, and before the reply header include, in place of the
copy: the policies, the request readers and their helpers then come from the
policy header, and the rest of the family header does not change. A project
that writes both headers has each policy and each reader in one file only. The
path has the rules of `reply_header`. The default table and the table of
`split_ops_guard` size each policy as the policy header does, so the include
gives the same code as the copy. `split_ops(true)` sizes each request policy by
its request (see below), so `policy_header` with `split_ops(true)` is an error.
In a settings file, `c.policy-header` needs `outputs.policy`.

Every operation with a `do` or `dump` gets an entry in `genl_ops`:

- Handlers have fixed names: `<family>_nl_<op>_doit` and `<family>_nl_<op>_dumpit`.
- A dump's `pre` and `post` hooks map to `.start` and `.done`. No prototypes
  are emitted for them, so declare them before including this header (putting a
  header in `kernel-family.headers` is an easy way). A dash in a `pre` or `post`
  name becomes an underscore, as in each other spec name: `pre: tiny-dump-start`
  gives `.start = tiny_dump_start`.
- `flags` sets `.flags` (`GENL_ADMIN_PERM`, `GENL_UNS_ADMIN_PERM`), and
  `dont-validate` sets `.validate` (`GENL_DONT_VALIDATE_STRICT`,
  `GENL_DONT_VALIDATE_DUMP`, `GENL_DONT_VALIDATE_DUMP_STRICT`).
- `genl_family` sets `.name` and `.version` from the uAPI macros,
  `.module = THIS_MODULE`, `.ops`, `.n_ops`, and `.resv_start_op` (the command
  count).

The default `genl_ops` entries intentionally omit per-op policies because
handlers parse requests directly against the generated policies: the kernel
does not parse the request, so `info->attrs` is `NULL` in a `doit`. Because of
that, any `dump` with request attributes must include `dump` in
`dont-validate`, or generation fails. The split table below has a policy for
each request.

| Builder method                      | CLI flag                           | Effect                                                                    |
| ----------------------------------- | ---------------------------------- | ------------------------------------------------------------------------- |
| `validate_guard("<MACRO>")`         | `--validate-guard <MACRO>`         | Wrap `.validate` in `#ifdef <MACRO>`                                      |
| `resv_start_op_guard("<MACRO>")`    | `--resv-start-op-guard <MACRO>`    | Wrap `.resv_start_op` in `#ifdef <MACRO>`                                 |
| `parallel_ops(true)`                | `--parallel-ops`                   | Set `.parallel_ops = true` on `genl_family`                               |
| `netnsok(true)`                     | `--netnsok`                        | Set `.netnsok = true` (allow the family in all network namespaces)        |
| `kernel_include_prefix("<PREFIX>")` | `--kernel-include-prefix <PREFIX>` | Write `<PREFIX>` before the uAPI include of the policy and family headers |
| `policy_header("<PATH>")`           | `--policy-header <PATH>`           | Include the policy header in place of a copy of its policies and readers  |
| `reply_header("<PATH>")`            | `--reply-header <PATH>`            | Include the reply header and write a message function for each reply      |
| `split_ops(true)`                   | `--split-ops`                      | Write a `genl_split_ops` table (see below)                                |
| `split_ops_guard("<MACRO>")`        | `--split-ops-guard <MACRO>`        | Write the `genl_split_ops` table under `#ifdef <MACRO>`, else `genl_ops`  |

Guards must be valid C identifiers; without a guard, the field is emitted
unconditionally.

An event operation has `event`, and no `do`, `dump` or `notify`. It
has its entry in the command enum of the uAPI header, but no policy, no handler
prototype and no entry in the operation table. Kernel code sends it by hand
with the generated command name, for example as the first message of a dump
that can wait, so that the first read of the reader returns at once. The
family header does not use the `mcgrp` of an event operation.

Your hand-written kernel `.c` file still handles:

- Filling replies (or the records of the reply header, see below)
- Checking the values that a request reader gives, for example a required
  attribute
- Implementing each handler plus any `pre`/`post` hooks
- Registering and unregistering `<family>_nl_family`

The family header rejects specs that use `pre`/`post` on `do` (unless
`split_ops(true)` is set), `config-cond`
(not on an event operation, which has no entry),
`kernel-family.sock-priv`, `notify`, `event` together with `do` or `dump`,
`mcgrp` on an operation that is not an event operation, `mcast-groups`, or have no `do`/`dump` operations at all (other outputs still allow those keys). It
also rejects `pre`/`post` names that collide with symbols generated in the
family or uAPI header (include guards, policies, request readers, handlers,
family/ops records, uAPI macros, and enum constants). Multiple operations can share the same `pre`
or `post` function; enum tags and kernel macros like `current` or `NULL` aren't
checked.

## Kernel reply header

The reply header holds the writers of the replies. For each reply it has a
record (a struct) and a put function that writes the record as attributes.
A handler fills the record and calls one function; it does not call
`nla_put` for each attribute. The header includes `<net/genetlink.h>`,
`<net/netlink.h>` and the uAPI header, and it does not need the family
record.

| Spec item                                | Record                                     | Functions                                                               |
| ---------------------------------------- | ------------------------------------------ | ----------------------------------------------------------------------- |
| reply of `do` and `dump` of an operation | `struct <family>_nl_<op>_attrs`            | `<family>_nl_<op>_attrs_put(msg, x)`                                    |
| `do` and `dump` replies with other lists | `<family>_nl_<op>_do_attrs`, `_dump_attrs` | one put function for each                                               |
| `event` with attributes                  | `struct <family>_nl_<op>_attrs`            | `<family>_nl_<op>_attrs_put(msg, x)`                                    |
| attribute set that a reply nests         | `struct <family>_nl_<set>`                 | `<family>_nl_<set>_put(msg, x)`, `<family>_nl_<set>_nest(msg, type, x)` |
| item set of a list put by value          | only if another use needs it, as above     | `<family>_nl_<set>_put_values(msg, …)`, `_nest_values(msg, type, …)`    |
| `dump` reply with a partial list         | as above                                   | `<family>_nl_<op>_attrs_put_partial(msg, x)`; `_put` only for a `do`    |

A record of an operation holds the attributes of its reply list. A record of
a nested set holds each attribute of the set, other than `pad` and `unused`.
Each field has the C name of its attribute:

| Attribute                    | Field                                                            |
| ---------------------------- | ---------------------------------------------------------------- |
| `u8` to `u32`, `s8` to `s32` | `u8` to `s32`; the enum type when `enum:` names an enum          |
| `u64`, `s64`                 | `u64`, `s64`                                                     |
| `uint`, `sint`               | `u64`, `s64`: 4 bytes on the wire when the value fits, else 8    |
| `byte-order: big-endian`     | a host-order value; the put function changes the order           |
| `flag`                       | `bool`                                                           |
| `string`                     | `const char *`                                                   |
| `binary`                     | `struct <family>_nl_binary { const void *data; u16 len; }`       |
| `nest`                       | `const struct <family>_nl_<set> *`                               |
| `multi-attr`                 | a list: a step, a pushed list or a list put by value (see Lists) |

A put function returns 0, or the first error. A required pointer that is
`NULL` gives `-EINVAL`. A put that does not fit gives `-EMSGSIZE`; the nest
function then cancels its nest, and the message function cancels the
message, so the buffer is as it was before the call. The one exception is the
partial put function of a dump reply (see Partial list).

### Lists

A `multi-attr` attribute is a list. A list has one of three forms. In each
form the generated code allocates no memory and holds no array of the list.
`T` is the same in the first two forms: the record of the nested set, or the
C type of a scalar, a string or a binary.

| Form                         | Field                                                                                          | Use it when                                                    |
| ---------------------------- | ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| step (default)               | `struct { int (*next)(void *ctx, T *out); void *ctx; }`                                        | your handler owns a cursor over the list                       |
| pushed (`push`)              | `struct { int (*each)(void *ctx, int (*put)(void *to, const T *item), void *to); void *ctx; }` | the kernel owns the walk and calls your function for each item |
| put by value (`push_values`) | `struct { void *ctx; }`                                                                        | a hot list of flat items                                       |

A walk that the kernel owns (the shape of `idr_for_each` or
`bus_for_each_dev`) cannot give one item for each call of a step: a step
must start the walk again for each item, or copy the list first. Use the
pushed form for such a walk.

**Step.** For each item the put function calls the step function of the list:
`next(ctx, &item)` fills the item and returns 1, returns 0 at the end of the
list, or returns a negative error. The put function returns that error. A
list with a `NULL` step gives `-EINVAL`; an empty list writes no attribute.

```c
static int tally_tag_step(void *ctx, u32 *out)
{
	size_t *i = ctx;

	if (*i == ARRAY_SIZE(tally_tags))
		return 0;

	*out = tally_tags[(*i)++];

	return 1;
}
```

**Pushed.** The put function calls `each(ctx, put, to)` one time, at the
place of the attribute in the reply. `put` is a generated function and `to`
is its state: pass both on and do not look inside them. `put(to, &item)`
writes one item and returns 0, `-EMSGSIZE` when the item does not fit, or
`-EINVAL` for a required `NULL` pointer in the item. The contract of `each`:

- call `put` for each item, in order;
- at the first error from `put`, stop the walk and return that error;
- at the end of the walk, return 0; or return your own negative error.

The put function of the record returns what `each` returns. A walk with no
item writes no attribute. A `NULL` `each` gives `-EINVAL`. With
`push("walk.tag")`, a walk over a table with a callback gives each tag to
`put`:

```c
struct tally_tag_to {
	int (*put)(void *to, const u32 *item);
	void *to;
};

static int tally_tag_one(const struct tally_entry *e, void *arg)
{
	struct tally_tag_to *x = arg;

	return x->put(x->to, &e->tag);
}

static int tally_tag_each(void *ctx, int (*put)(void *to, const u32 *item), void *to)
{
	struct tally_tag_to x = { put, to };

	return tally_for_each(tally_tag_one, &x);
}

struct tally_nl_walk_attrs x = { .tag = { tally_tag_each, NULL } };
```

**Put by value.** The step and the pushed form give each item through a
record and a function pointer. A list put by value has neither: your code
puts each item with its values, and each call is by name, so the compiler can
inline the whole path. Only a list of nests whose item set is flat (no nest,
no list, not a `one_of` set) can have this form. For each such item set the
reply header has two `static __always_inline` functions:

```c
int <family>_nl_<set>_put_values(struct sk_buff *msg, <parameters>);
int <family>_nl_<set>_nest_values(struct sk_buff *msg, int type, <parameters>);
```

Each attribute of the set gives a parameter group, in the order of the set:

| Attribute          | Parameters                                         |
| ------------------ | -------------------------------------------------- |
| scalar or flag     | its field type, by value                           |
| `string`           | `const char *x`; `NULL` gives `-EINVAL`            |
| `binary`           | `const void *x, u16 x_len`; `NULL` gives `-EINVAL` |
| optional attribute | `bool has_x`, then the group of the attribute      |

The bytes that `_put_values` writes are the bytes that `_put` writes for the
same values. `_nest_values` opens the nest, calls `_put_values`, and closes
the nest, or cancels it on an error, as `_nest` does.

The record of the item set and its `_put` and `_nest` are in the header only
if the reply also nests the set in another way: a single nest, a step or a
pushed list. They come before `_put_values`. A set whose only use is a list
put by value has no record.

The record of the operation (or of the set) that holds the list has only
`void *ctx` for it, and the reply header declares, before the record put:

```c
static __always_inline int <record>_<attr>_each(void *ctx, struct sk_buff *msg, int type);
```

The record put calls `<record>_<attr>_each(x-><attr>.ctx, msg, type)` one
time, at the place of the attribute, and returns its error. You define this
function after you include the header. The contract of `_each`:

- call `_nest_values(msg, type, …)` for each item, in order;
- at the first error, stop and return that error;
- at the end, return 0; or return your own negative error.

A header with a list put by value and no `_each` function does not build.
With `push_values("counters.counter")`, the stock family of the tests puts
each counter of a table:

```c
static __always_inline int stock_nl_counters_attrs_counter_each(void *ctx, struct sk_buff *msg, int type)
{
	const struct counters *x = ctx;
	size_t i;
	int err;

	for (i = 0; i < x->n; i++) {
		const struct counter *c = &x->v[i];

		err = stock_nl_counter_nest_values(msg, type, c->name, c->unit, c->count, true, c->limit, c->mark, c->len);

		if (err < 0)
			return err;
	}

	return 0;
}

struct stock_nl_counters_attrs x = { .counter = { &counters } };
```

Against a step, this form saves the item record that the step fills and the
put function reads back, and each call through a function pointer; the whole
path from the record put to `nla_put` inlines.

A list of scalars or strings has no item set, so it cannot be put by value:
use a step or a pushed list for it.

In each form, when an item does not fit, the nest function cancels its nest
and the message function cancels the message, so the buffer is as it was
before the call. A partial list is the exception (see below). The item of a
list of nests is a record, and its lists have a form again: the path of a list
in a nested set has the set as `<owner>`.

**Partial list.** Use it when one entry of a dump can be larger than one dump
buffer. With `partial("<op>.<attr>")`, the step list `<attr>` of the dump
reply of `<op>` can stop at an item that does not fit. The list must be the
last attribute of the dump reply, and a step: not `push` and not
`push_values`. The dump reply function then puts the record with
`<family>_nl_<op>_attrs_put_partial(msg, x)`. The reply header has the
plain put function of the record only when the do reply puts the same record.
The dump reply function returns:

| Return           | Meaning                                                                                                                  |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------ |
| 0                | the whole message is in the buffer                                                                                       |
| 1                | the message is in the buffer and ended, but its list stopped early: the item that `next` gave last is not in the message |
| a negative error | the buffer is as it was before the call                                                                                  |

The dump reply returns 1 only when at least one item of the list is in the
message: a message with no item makes no progress. When no item is in the
message, an item that does not fit gives `-EMSGSIZE` and cancels the message,
as without the setting: behind other messages, return `skb->len` and start the
entry again in the next buffer; in an empty buffer, it is the error of the
dump. Only `-EMSGSIZE` from the put of an item
stops the list early; an error of `next` or `-EINVAL` is returned as before.
The do reply of the same operation does not change.

Your handler owns the cursor. When the dump reply returns 1, move the cursor
back to the item that `next` gave last, return `skb->len`, and start the next
message of the entry at that item. Thus each entry at the end of a buffer is
split, also when it is small. A reader of a large dump gets one entry in more
than one message, and must join the lists of these messages.

The generated code waits on no lock: it calls only the attribute and message
functions of the kernel and your `next`, `each` and `_each` functions. A function of
yours that takes a lock decides itself if the handler can sleep.

### Required and optional fields

The settings have the names and the paths of `netlinker-build`. Each attribute
is required, unless a setting makes it optional. Each list is a step, unless
`push` makes it a pushed list or `push_values` makes it a list put by value:

| Builder method                    | CLI flag                         | Effect                                                           |
| --------------------------------- | -------------------------------- | ---------------------------------------------------------------- |
| `optional("<owner>.<attr>")`      | `--optional <owner>.<attr>`      | Optional in the record of the set or of the operation `<owner>`  |
| `optional_request("<op>.<attr>")` | `--optional-request <op>.<attr>` | Optional in requests only: no change to a reply                  |
| `optional_reply("<op>.<attr>")`   | `--optional-reply <op>.<attr>`   | Optional in the reply record of the operation only               |
| `one_of("<set>")`                 | `--one-of <set>`                 | The record of the set holds one attribute: a tagged union        |
| `push("<owner>.<attr>")`          | `--push <owner>.<attr>`          | A pushed list in the record of the set or of the operation       |
| `push_values("<owner>.<attr>")`   | `--push-values <owner>.<attr>`   | A list put by value in the record of the set or of the operation |
| `partial("<op>.<attr>")`          | `--partial <op>.<attr>`          | A step list of the dump reply that can stop early (see Lists)    |

An optional pointer (a string, a binary or a nest) is absent when it is
`NULL`. An optional scalar has a presence bit in `x->present`. A flag is
absent when it is `false`, and a list is absent when it is empty, so neither
can be optional. A `one_of` set needs each attribute optional. Its record has
`enum <family>_nl_<set>_kind kind` (the variants start at 1) and an anonymous
union; a kind that names no variant gives `-EINVAL`.

### 64-bit values

A `u64` or `s64` attribute uses `nla_put_u64_64bit` with the first `pad`
attribute of its set, so that the value is aligned on a host that needs it. A
set with a 64-bit attribute in a reply and no `pad` attribute is an error at
generation.

### Message functions

With `reply_header("<path>")`, the family header includes the reply header
after its own includes, and writes a message function for each reply after
the family record:

| Function                                  | Use it in  | Kernel functions                                                   | Returns                                                  |
| ----------------------------------------- | ---------- | ------------------------------------------------------------------ | -------------------------------------------------------- |
| `<family>_nl_<op>_do_reply(info, x)`      | a `doit`   | `genlmsg_new`, `genlmsg_put_reply`, `genlmsg_end`, `genlmsg_reply` | 0, or a negative error                                   |
| `<family>_nl_<op>_dump_reply(skb, cb, x)` | a `dumpit` | `genlmsg_put` with `NLM_F_MULTI`, `genlmsg_end`, `genlmsg_cancel`  | 0, 1 for a partial list (see Lists), or a negative error |
| `<family>_nl_<op>_event(skb, cb[, x])`    | a `dumpit` | as the dump reply, with the command of the event                   | 0, or a negative error                                   |

A do reply makes its message with `genlmsg_new(NLMSG_DEFAULT_SIZE,
GFP_KERNEL)`, so the caller must be able to sleep: do not hold a spinlock
when you call it. A reply that is larger than `NLMSG_DEFAULT_SIZE` gives
`-EMSGSIZE`. A dump reply writes into the buffer of the dump and returns
`-EMSGSIZE` when the buffer is full: your `dumpit` then returns `skb->len`
and continues from that item at its next call. Without `reply_header`, the family header is as
before.

Before, a handler wrote each attribute:

```c
static int tally_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct sk_buff *msg = genlmsg_new(NLMSG_DEFAULT_SIZE, GFP_KERNEL);
	void *hdr;

	if (!msg)
		return -ENOMEM;

	hdr = genlmsg_put_reply(msg, info, &tally_nl_family, 0, TALLY_CMD_GET);

	if (!hdr || nla_put_u32(msg, TALLY_A_ID, 1) ||
	    nla_put_string(msg, TALLY_A_NAME, "one")) {
		nlmsg_free(msg);

		return -EMSGSIZE;
	}

	genlmsg_end(msg, hdr);

	return genlmsg_reply(msg, info);
}
```

With the reply header, it fills the record:

```c
static int tally_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
	struct tally_nl_get_do_attrs x = { .id = 1, .name = "one" };

	return tally_nl_get_do_reply(info, &x);
}
```

### Kernel functions

| Kernel function                                                | Since |
| -------------------------------------------------------------- | ----- |
| `nla_put`, `nla_put_u8`, `nla_put_u16`, `nla_put_u32`          | < 3.0 |
| `nla_put_be16`, `nla_put_be32`, `cpu_to_be16`, `cpu_to_be32`   | < 3.0 |
| `nla_put_flag`, `nla_put_string`                               | < 3.0 |
| `nla_nest_start`, `nla_nest_end`, `nla_nest_cancel`            | < 3.0 |
| `genlmsg_new`, `genlmsg_put`, `genlmsg_put_reply`              | < 3.0 |
| `genlmsg_end`, `genlmsg_cancel`, `genlmsg_reply`, `nlmsg_free` | < 3.0 |
| `NETLINK_CB(skb).portid`                                       | 3.7   |
| `nla_put_u64_64bit`                                            | 4.7   |

The reply header needs Linux 4.7 when a reply has a 64-bit attribute, else
Linux 3.7. `uint` and `sint` do not use `nla_put_uint` (Linux 6.7): the put
function writes 4 or 8 bytes with `nla_put_u32` or `nla_put`. From Linux 5.2,
`nla_nest_start` sets `NLA_F_NESTED` on each nest; an older kernel writes the
nest without that flag.

The reply header refuses a reply with `sub-type`, a `multi-attr` flag, a nest
with no `nested-attributes`, an operation with `notify` or `mcgrp`, and a
family with no reply attributes. A record with no field, or a field named
`present` or `kind` next to the presence bits or the kind, is an error too.
A `push` path that names no attribute, or an attribute that is not a
`multi-attr` attribute of a reply, is an error at generation. A
`push_values` path is an error when it names no attribute, an attribute that
is not a `multi-attr` nest of a reply, a list of scalars or strings, a list
whose item set has a nest, a list or a `one_of` setting, or a list that
`push` names too. A `partial` path is an error when it names no operation, an
operation with no dump reply, an attribute that is not in the dump reply, an
attribute that is not `multi-attr`, an attribute that is not the last of the
dump reply, or a list that `push` or `push_values` names. An item attribute
with the name of a parameter or a local of the values functions (`msg`,
`type`, `nest`, `err`) is a name collision.

### Split operation table

With `split_ops(true)` the family header has the table that the kernel's
`ynl-gen-c --mode kernel` writes for a plain family. It needs Linux 6.2 or
later.

- Each request policy is sized to the largest attribute that the request
  names, not to the max of its set: `relay_get_nl_policy[RELAY_A_PEER + 1]`.
  A request attribute above it is refused by the kernel as unknown. Nested
  policies keep the size of their set. The policy header does not change,
  so the family header cannot include it: `policy_header` is an error here.
  The request reader of the operation parses with the same size, so it
  reads no entry past the end of the policy. A handler that parses a request
  without the reader must pass `ARRAY_SIZE(<policy>) - 1` as the max type,
  not `<FAMILY>_A_MAX`: the kernel reads one policy entry for each attribute
  type up to the max type.
- `struct genl_split_ops <family>_nl_ops[]` has one entry for each `do` and
  one for each `dump`, in command order, with `.policy` and `.maxattr` when
  the mode has request attributes, and `.flags` with the spec flags and
  `GENL_CMD_CAP_DO` or `GENL_CMD_CAP_DUMP`. `genl_family` gets `.split_ops`
  and `.n_split_ops` in place of `.ops` and `.n_ops`.
- The kernel validates each request strictly against its policy before the
  handler runs, and `CTRL_CMD_GETPOLICY` shows the policies. A `doit` can
  read `info->attrs`, and a `dump` finds them through `genl_dumpit_info(cb)`.
  The request reader checks and parses the request again with the same
  policy. The kernel has already refused each error that the reader finds
  but one: the kernel accepts a second attribute of one type that is not
  `multi-attr`, and the reader refuses it as `duplicate attribute`. The
  reader also gives the record and the cursors of the request, so a handler
  that uses it is the same for both tables. A `dump` with request attributes no longer needs `dump` in
  `dont-validate`.
- A `multi-attr` attribute has one policy entry, and the kernel checks each
  instance against it; `info->attrs` holds the last instance only, so a
  handler that takes several walks the message.
- `dont-validate` goes to the entry of its mode: `strict` to the `do`, `dump`
  and `dump-strict` to the `dump`.
- `pre` and `post` on a `do` give `.pre_doit` and `.post_doit`. As for a dump,
  no prototype is written; declare them before the header, with the 6.2
  signature: `int pre(const struct genl_split_ops *ops, struct sk_buff *skb,
  struct genl_info *info)` and `void post(...)` with the same arguments.
- `.n_split_ops` is one byte, so the table can have at most 255 entries.

`split_ops_guard("<MACRO>")` writes the same split table under
`#ifdef <MACRO>` and the default `genl_ops` table under `#else`, and the
matching members of `genl_family`. The consumer defines the macro when the
kernel has `struct genl_split_ops`; a Linux 6.2 or later kernel always has it,
so a configure check can test for the struct. In the `#else` branch the
kernel does not parse the request: `info->attrs` is `NULL`, and the handler
reads the request with its reader, as with the default table. The policies
keep the size of their set in both branches, as in the default output, so
the reader, and a handler that parses with `<FAMILY>_A_MAX`, read no entry
past the end of the array; the split entries give `.maxattr` the largest
attribute of the request, and the kernel refuses an attribute above it as
unknown. Because the `genl_ops` table is always written, the rules of the default table still apply: no `pre` or `post` on a `do`, and a
`dump` with request attributes needs `dump` in `dont-validate`.

## User-space header (libnl3)

The user header targets programs using libnl3 3.5 or newer. It includes the
libnl3 headers, the uAPI header, and the runtime header (configured with
`runtime_header("<path>")`, default `netlinker.h`). All generated identifiers
start with `<family>_nl_`, except the name functions of the enums.

For each enum definition, the user header has
`static inline const char *<family>_<enum>_str(enum <family>_<enum> x)`: the
tag of the enum in the uAPI header, then `_str`. It gives the entry name as the
spec writes it, or `NULL` for a value with no entry. Of two entries with the
same value, it gives the first. A flags definition gets no such function.

For every reply attribute set (and anything it nests), the generator emits
`struct <family>_nl_<set>` and `<family>_nl_<set>_parse`:

- Every attribute has a presence bit in `present`.
- Scalars use their standard C types (`uint` and `sint` are 64-bit).
- `flag` attributes only have a `present` bit.
- `string` is `const char *`; `binary` is `struct netlinker_binary` (pointer + length).
- `nest` is `const struct nlattr *`, decoded with `<family>_nl_<set>_parse_nest`.
- `multi-attr` is `struct netlinker_cursor`, iterated via
  `<family>_nl_<set>_<attribute>_next` (returns `1` per item, `0` at the end).

Each `do` or `dump` request with attributes gets
`struct <family>_nl_<op>_<mode>_req` (using the same `present` bits) and
`<family>_nl_<op>_<mode>_put` (returns `0` or `-EMSGSIZE`), and
`<family>_nl_<op>_<mode>_size` gives the number of bytes that the put adds.
Strings are `const char *`, binaries are pointer and length, `multi-attr` fields
are pointer and count, and nests point to `struct <family>_nl_<set>_req`
(written with `NLA_F_NESTED`). A request nest with no attribute goes out as its
header alone.

Each operation mode gets a wrapper function:

```c
typedef int <family>_nl_<op>_fn(const struct <family>_nl_<set> *x, void *arg);

int <family>_nl_<op>_dump(struct netlinker_sock *s, int family,
                          const struct <family>_nl_<op>_dump_req *req,
                          <family>_nl_<op>_fn *fn, void *arg,
                          struct netlinker_error *e);
```

`<family>_nl_<op>_do` has the same signature. `req` is omitted when the request
takes no attributes, and `fn`/`arg` are omitted when the reply has none. Calls
return `0` or a negative errno:

- Each reply is parsed into a stack-allocated struct and passed straight to
  `fn`, with zero per-message heap allocation.
- Strings, binaries, nests, and cursors point directly into the netlink message
  buffer and are only valid until `fn` returns; copy anything you need to keep.
- Returning `0` from `fn` continues the dump; any other return value aborts it
  and is returned to the caller. Aborting early or hitting an error closes the
  socket (since unread messages may still be queued); the next call on the same
  `struct netlinker_sock` opens a fresh socket automatically.
- If the kernel sets the dump-interrupted flag on any message of the answer,
  `fn` still receives every message and `e->interrupted` is set, also when the
  call returns a kernel error. A call with no other error then returns
  `-EINTR`, so you know to retry for a consistent snapshot.
- Parsing is strict: unknown attributes, wrong lengths, non-NUL-terminated
  strings, or out-of-range values return `-EPROTO`. `pad` and `unused` are
  skipped. Duplicate non-`multi-attr` attributes keep the last value. The
  reply's command byte is not checked, apart from the event skip below.
- On kernel errors, `e->code` holds the errno, `e->text` holds the extack
  message (with `e->cut` set if truncated), and `e->offset` holds the offending
  attribute offset when `e->has_offset` is set.

Example using a `tiny` family whose `get` dump replies with attribute set `tiny`:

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

When the family has event operations, the user header has
`<family>_nl_event`, and each reader of a reply skips a message whose command is
an event operation: `fn` is not called for it and the read goes on. A dump
with no reply attributes also skips it. An event is skipped by the readers
today; its attributes are not given to a caller yet. A family with no event
operation gets no such code.

The user header rejects `mcast-groups`, operations with `notify` or `mcgrp`,
events with `do` or `dump`,
`sub-type` attributes, `multi-attr` flags, request nests without
`nested-attributes`, reply sets containing only `pad`/`unused`, and attribute
names that turn into a C keyword or `present` (after replacing `-` with `_`).
`runtime_header` follows the same path rules as `uapi-header`.

## Runtime header

`runtime()`, `write_runtime`, and `check_runtime` manage the shared runtime
header. It doesn't depend on any spec or family, so generate it once and share
it across every user header in your project.

It provides `struct netlinker_sock` (zero-initialized means closed;
`netlinker_close` frees it), `struct netlinker_error`, `netlinker_family` for
resolving family IDs by name, the request loop, and attribute helpers. Extended
acks are enabled, and it only uses APIs available since libnl3 3.5. Link with
`libnl-3` and `libnl-genl-3` (`pkg-config --libs libnl-genl-3.0`).

`netlinker_open` makes one request message of `NETLINKER_REQUEST` bytes and one
receive buffer (`struct netlinker_io`, pointed to by the socket), and each
request uses them again: a call allocates nothing on the heap. The receive
buffer has the `NETLINKER_BUFFER` of the file that opened the socket, so files
with different values can share one socket. The runtime sends the request and
reads its replies itself, not with `nl_send_auto` and `nl_recvmsgs`; libnl3
still opens the socket and resolves families. Each datagram must come from the
peer port of the socket (the kernel, unless the caller set another one), and
each message must carry the port of the socket, or the call fails with `-EIO`
and closes the socket. A message with a wrong sequence number, any but the one
of the request, is refused: the callback gets no more messages, the call reads
its answer to the end, so the socket stays in step, and then fails with
`-EIO`; the socket stays open and serves the next call. The Rust client
refuses the same messages with `Error::WrongSequence`, except a notification
(sequence number 0), which it skips; the runtime joins no multicast group, so
its socket gets none unless the caller joins one. A socket that the caller connected
itself (`s.sk` set, `s.io` `NULL`) gets the buffers on its first call.

Each call computes the size of its request first. A request larger than
`NETLINKER_REQUEST` (32768 bytes, the send buffer that libnl3 gives a socket by
default) ends the call with `-EMSGSIZE` before anything is sent, and the socket
serves the next call.

Each `do` follows one rule:

- A `do` whose operation has reply attributes does not ask for an ACK. The
  kernel answers it with exactly one message, the reply or an error message,
  so the call ends at the first reply message that is not part of a multipart
  reply. This saves one message for each call.
- A `do` with no reply attributes asks for the ACK, because without it a
  success sends nothing. The ACK ends it.
- In a family with event operations every `do` asks for the ACK, so that an
  event message that the reader skips does not end the call.
- A dump does not ask for an ACK. The netlink core, not the handler, ends a
  dump with its done message, and the reads of a dump wait for it.

The kernel runs the handler of a `do` inside the send of the request, so its
reply, its error message and its ACK are queued when the send returns. The
reads of a `do` therefore do not wait (`MSG_DONTWAIT`): when nothing is
queued, the call fails at once with `-ENOMSG`. The socket stays open and
serves the next call: the handler has returned, so no reply comes later, and
closing a socket that a consumer may bind a session to is the caller's choice.
A message that did come later would carry an old sequence number, and the next
call refuses it with `-EIO` and keeps the socket open. So a kernel handler must send its reply before it
returns: a handler that returns success with no reply, or replies later from a
work queue, a thread or a callback, gives `-ENOMSG`.

The reader reads each datagram one time, into the receive buffer.
`netlinker_open` also turns off the look-ahead read of libnl3
(`nl_socket_disable_msg_peek`) and sets the same size with
`nl_socket_set_msg_buf_size`, for the reads that libnl3 makes itself. The
default is 32768: the kernel sizes each datagram of a dump from the largest
buffer that the reader gave, up to 32 KiB, unless the dump asks for more with
`min_dump_alloc` in its kernel handler. A single (`do`) reply has the size that
its kernel handler chose. A datagram that is larger than the buffer is an error
(`-EIO`) that closes the socket, not a silent cut. If a family sends larger
datagrams, define `NETLINKER_BUFFER` to a larger value before the runtime
header is included in the file that opens the socket. A datagram with no
message is skipped and the read goes on.

`NETLINKER_BUFFER` sets one size for each read of each operation. When only a
few operations send a single record with no size bound at compile time (for
example, a record with a list that grows with the machine), name them in the
`sized_reads` setting instead:

```rust
let builder = netlinker_c::configure().sized_reads(["get-stats", "get-routes"]);
# drop(builder);
```

Each reader of a named operation (`do` and `dump`) calls
`netlinker_run_sized`. It looks at the size of each datagram first
(`MSG_PEEK | MSG_TRUNC`), and reads a datagram larger than the receive buffer
into a buffer of its own size, which it frees after the messages of the
datagram are read. The other operations keep the fixed buffer. Use
`NETLINKER_BUFFER` when each reply of the family has a known bound, and
`sized_reads` when one or two operations have no bound. A sized read of a
datagram with no message, for example a datagram of 0 bytes, ends the call with
`-EPROTO` and closes the socket. A name that is
no operation, an operation with no reply, or a name given two times is an
error.

`netlinker_open` also asks the kernel for capped error messages
(`NETLINK_CAP_ACK`): an error message then holds only the header of the failed
request, not the whole request, so a large failed request does not overflow
the buffer and hide its error. Define `NETLINKER_CAP_ACK` to `0` before the
runtime header is included to turn this off; then each error message holds a
copy of the whole request, and an error to a request larger than the buffer is
`-EIO`.

## Spec validation and limits

`netlinker-c` is strict about its input and reports the failing location on
error:

- **Plain `genetlink` only.** Other protocols, non-plain keys (`version`,
  `attr-cnt-name`, `attr-max-name`, `max-by-define`, `unterminated-ok`,
  `c-family-name`), and explicit `value` numbers that produce a `0` or leave a
  gap are rejected. Unsupported plain keys (`async-prefix`, `async-enum`,
  definitions with `header` or non-`uapi` `scope`, and `indexed-array` or
  `nest-type-value` in policies) also error.
- **Kernel size limits.** Attribute IDs cap at `16383`, operation IDs at `255`
  (single-byte genetlink command; `254` operations max for the family header
  because `.resv_start_op` is also one byte), family names at `15` bytes
  (kernel's 16-byte buffer including NUL), and enum values plus their trailing
  count must fit in a C `int`.
- **No name collisions or empty policies.** Duplicate names in any spec list
  fail, as do distinct names that collapse to the same C identifier (such as
  `foo-bar` and `foo_bar`, or an entry named `max` with `render-max`). In the
  policy and family headers, duplicate request attributes and requests (or
  nested request sets) containing only `pad`/`unused` fail. Both headers also
  validate every uAPI attribute/command enum so colliding constants can't break
  policy bounds; policy-only runs skip unrelated uAPI definitions and
  cross-header collisions.
- **Valid C identifiers.** Enum tags and `pre`/`post` names can't be C99..C23
  or GNU C (`asm`) keywords (case-sensitive, so `INT` and `int-x` are fine).
  User-supplied text can't produce a file-scope C identifier starting with `_`
  (such as `pre: _walk`, `enum-name: _Commands`, `name-prefix: _x-`, or family
  `_x`); generator-owned include guards and `__<PREFIX>MAX` keep standard
  kernel spelling.
- **Safe C text and SPDX.** `uapi-header` and `kernel-family.headers` must be
  plain relative paths (`[A-Za-z0-9./_-]`). SPDX lines allow only valid SPDX
  expression characters, string constants and spec paths reject control
  characters, and `doc` strings allow only whitespace control characters.
  String constants escape `"`, `\`, and `?` (avoiding trigraphs), and `/*`/`*/`
  inside `doc` or spec paths are broken up inside comments. Calling
  `license("<SPDX>")` requires `# SPDX-License-Identifier: <SPDX>` on line 1.

## Rust API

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
let policy = configure().license("MIT").generate(&source, Output::Policy)?;

assert!(policy.contains("[TINY_A_ID] = { .type = NLA_U32, },"));
# Ok::<(), netlinker_c::Error>(())
```

`write` writes a generated header to disk, and `check` compares a committed
file against fresh output and reports the first differing line (handy for a
freshness test).

`from_settings(file)` reads a [settings file](#settings-file) and gives the
configured builder with its outputs: `write(root)` writes each output below
`root`, and `check(root)` gives each output that differs from its file.
`configure_with(&records, &c)` gives a builder with the `records` and `c`
sections of a file.

## Install

From a package, with no Rust toolchain: the GitHub release `netlinker-v<version>`
of the same version holds an RPM and a deb of `netlinker-c` for `x86_64` and
`aarch64`, and a `SHA256SUMS` file. The program is linked
statically, so one package serves each distribution of its format:

```sh
sha256sum --check --ignore-missing SHA256SUMS
sudo dnf install ./netlinker-c-*.x86_64.rpm
sudo apt-get install ./netlinker-c_*_amd64.deb
```

From cargo:

```sh
cargo install netlinker-c --features cli
```

## CLI

The `netlinker-c` program (see [Install](#install)):

```sh
netlinker-c specs/tiny.yaml --uapi include/uapi/linux/tiny.h --policy tiny_nl_policy.h
netlinker-c specs/tiny.yaml --uapi include/uapi/linux/tiny.h --policy tiny_nl_policy.h --check
netlinker-c specs/tiny.yaml --family tiny_nl_family.h --resv-start-op-guard HAVE_RESV_START_OP
netlinker-c specs/tiny.yaml --reply tiny_nl_reply.h --optional get.name --family tiny_nl_family.h --reply-header tiny_nl_reply.h
netlinker-c specs/tiny.yaml --family tiny_nl_family.h --split-ops-guard HAVE_GENL_SPLIT_OPS
netlinker-c specs/tiny.yaml --user tiny.h --runtime-header netlinker.h
netlinker-c specs/tiny.yaml --user tiny.h --sized-read get-stats --sized-read get-routes
netlinker-c --runtime netlinker.h
netlinker-c --settings stock.settings.yaml --root include
```

`--check` writes nothing; it prints every out-of-date file and exits `1` (other
errors exit `2`). `--kernel-doc`, `--license <SPDX>`, and the family-header
flags work with `--check` as well. Option dependencies are enforced: family
flags, `--policy-header` and `--reply-header` require `--family`, `--optional`,
`--optional-request`, `--optional-reply`, `--one-of`, `--push`, `--push-values` and `--partial` require `--reply`,
`--kernel-include-prefix` requires `--policy`, `--family` or `--reply`, `--kernel-doc` requires `--uapi`, `--runtime-header` and
`--sized-read` require `--user`, `--split-ops` and `--split-ops-guard` exclude each other, and `--runtime`
takes no spec.

`--settings <FILE>` writes each output of a [settings file](#settings-file)
below `--root <DIR>` (default: the current directory). It takes no spec and no
setting or output flag; `--check` works with it as well.

`netlinker-c --version` prints the version of the crate.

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

The `Generated from` line of each header gives the value of `spec` as the file
writes it, so the bytes, and `--check`, do not change with the working
directory.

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
| `c.policy-header`          | `netlinker-c`     | include path; needs `outputs.policy`  | none           | `policy_header` / `--policy-header`                 |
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

## Running the tests

The test suite compiles generated headers, so `cc` and `clang` must be on your
`PATH` (tests fail naming whichever compiler is missing). One property test
generates random specs and compiles every output with `clang` under `-std=c99`,
`-std=gnu11`, and `-std=c23`.

Runtime and user-header tests compile against stub headers on all platforms.
The reply tests in `tests/put.rs` compile the reply and family headers
against a user-space stand-in for the kernel functions in `tests/standin`,
run a driver, and compare each message with the bytes of the `netlinker`
encoder of the same spec.
The ignored integration tests in `tests/linux.rs` link against real libnl3 (and
one queries the running kernel for its generic netlink families), so they
require Linux, libnl3, and `pkg-config`:

```sh
cargo nextest run -p netlinker-c --run-ignored only -E 'not binary(live) and not binary(getpolicy)'
```

## Running the module test

`tests/module` is a small kernel module that serves the `tally` family of
`tests/module/tally.yaml` through the generated policy, family, and reply
headers. It uses each kernel feature of the generator: a do with and without a
reply, a dump with a filter, the list forms, nests, optional fields, a one-of,
each scalar type, policy refusals, a handler error with extack text, a dump
that resumes over several messages, and `parallel_ops`. It has no multicast
group, because the generators do not write one yet.

The same module serves a second family, `hush` (`tests/module/hush.yaml`),
which has no event operation, so each `do` with a reply asks for no ACK. The
ignored tests in `tests/live/hush.rs`, a module of the `live` binary, cover
that path in both clients, and a C program built from `tests/drivers/hush.c`
must print what the Rust client prints. They check:

- the netlink flags of each request, which the `echo` handler gives back:
  a `do` with a reply has no ACK flag, and a `do` with none (`mark`) has it;
- a reply with each scalar type, a nest, and each list form, and one that
  leaves out its optional fields;
- a handler error and policy refusals (a value out of range, an unknown
  attribute), with the extack text;
- a reply near the 32 KiB receive buffer of the C client and one above it,
  which the C client reads at its size;
- many `do`s in a row on one socket, with no message left over, and callers
  in parallel on their own sockets;
- a `do` after a dump, and after a dump left early;
- the handler bugs that the wire rule turns into errors: `mute` sends no
  reply (`-ENOMSG`, `Error::NoReply`), and `twice` sends its reply two times,
  so the next `do` refuses the second one (`-EIO`, `Error::WrongSequence`);
  each time the `do` after it gets its reply on the same socket.

The ignored tests in `tests/live.rs` talk to the loaded family with the Rust
client of the same spec and with a C program built from the user header and
libnl3, and check that both clients read the same records and refusals.
Without the family, they fail and tell you to load the module first. You need
Linux, the headers of the running kernel, libnl3, `pkg-config`, and root:

```sh
mkdir -p /tmp/tally
cp -R netlinker-c/tests/module/. /tmp/tally
mkdir -p /tmp/tally/include/linux /tmp/tally/include/tally /tmp/tally/include/hush
cargo run --features cli -p netlinker-c -- \
  --settings netlinker-c/tests/module/tally.settings.yaml --root /tmp/tally/include
cargo run --features cli -p netlinker-c -- \
  --settings netlinker-c/tests/module/hush.settings.yaml --root /tmp/tally/include
make -C "/lib/modules/$(uname -r)/build" M=/tmp/tally modules

echo "tally start" | sudo tee /dev/kmsg
sudo insmod /tmp/tally/tally.ko
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=sudo \
  cargo nextest run --all-features -p netlinker-c --test live --run-ignored only --no-fail-fast
sudo rmmod tally
sudo netlinker-c/tests/module/check-log.sh "tally start"
```

`check-log.sh` fails when the kernel log after the marker line has a warning,
a bug, an oops, or a report from KASAN, UBSAN, lockdep, RCU, `refcount_t`,
kmemleak, debug objects, list debugging, `FORTIFY_SOURCE`, or hardened
usercopy. CI runs these steps in the Kernel Module job.
CI also lists the `live` binary and runs `check-count.sh`, which fails when
fewer tests ran and passed than the binary holds, or when it holds none.

The settings file of the module sets `split-ops-guard: HAVE_GENL_SPLIT_OPS`,
so the default build registers the `genl_ops` table. The Kernel Module job
also builds the module with `ccflags-y += -DHAVE_GENL_SPLIT_OPS`, loads that
build, and runs all the `live` tests again, so the same tests pass against
the `genl_split_ops` table. There the kernel validates each request against
the policy of its operation before the handler runs; the handlers parse the
request again with the same policy, so they work under both tables. The
kernel refuses an unknown attribute before the reader does, with its own
extack text: `Unknown attribute type` above `.maxattr`, and `Unsupported
attribute` for a type with no policy entry. The job sets
`NETLINKER_LIVE_TABLE=split` for this run, and the tests that compare that
text expect the text of the table. It then loads the `ledger` module of `tests/split`
(settings file `tests/split/ledger.settings.yaml`, with `split-ops: true`),
and the ignored test in `tests/getpolicy.rs` reads its policies with
`CTRL_CMD_GETPOLICY`: each request has a policy of its own with only the
attributes it names, and an operation with no request attributes has the
empty policy that the kernel gives it to refuse each attribute. A kernel before
Linux 7.3 reports a dump-only operation under command 0, so the test reads
command 0 as `scan`, the one dump-only operation of `ledger`.
The kernel checks the split table when the family registers, so a table that
it refuses fails the load:

```sh
mkdir -p /tmp/split
cp -R netlinker-c/tests/split/. /tmp/split
mkdir -p /tmp/split/include/linux
cargo run --features cli -p netlinker-c -- \
  --settings netlinker-c/tests/split/ledger.settings.yaml --root /tmp/split/include
make -C "/lib/modules/$(uname -r)/build" M=/tmp/split modules

sudo insmod /tmp/split/ledger.ko
cargo nextest run --all-features -p netlinker-c --test getpolicy --run-ignored only
sudo rmmod ledger
```

### On a debug kernel

The Debug Kernel workflow runs the same module and the same live tests on a
longterm kernel built with KASAN, UBSAN, lockdep, atomic sleep checks, debug
lists and objects, SLUB debugging, kmemleak, `FORTIFY_SOURCE`, and hardened
usercopy (`tests/module/debug/kernel.config`). It runs each night, on demand,
and on a pull request that has the label `debug-kernel` or that changes
`tests/module` or the workflow. It boots the kernel with
[virtme-ng](https://github.com/arighi/virtme-ng), builds the module in the VM,
runs the live tests, and unloads the module. The gate is the kernel state: the
job fails on a new taint bit other than an out-of-tree or unsigned module, a
new kernel warning, an object in the kmemleak report, or lockdep turned off.
The log explains a failure: the job copies the kmemleak report into the kernel
log, and `check-log.sh` also catches the reports that leave no state, such as
suspicious RCU usage. `check-count.sh` runs too. Then, in a fresh boot,
`canary.sh` loads `tests/module/debug/canary` four times, and each time one
checker must fire, change the kernel state, and make `check-log.sh` fail.
Without that step, a clean state and log could also come from a checker that
is off.

To run it by hand on Linux, you need the kernel build packages, QEMU,
virtme-ng, libnl3, and `pkg-config`. Use the version and checksum of the
workflow, and the module directory and archive of the steps above:

```sh
netlinker-c/tests/module/debug/build-kernel.sh 6.18.67 <sha256> ~/kernel
cargo nextest archive --all-features -p netlinker-c --test live --archive-file /tmp/tally/live.tar.zst
vng --run ~/kernel/linux-6.18.67 --user root --rwdir "$PWD" --rwdir /tmp/tally \
  --append kasan_multi_shot --append printk.devkmsg=on \
  --exec "PATH=$PATH netlinker-c/tests/module/debug/live.sh $HOME/kernel/linux-6.18.67 \
    /tmp/tally /tmp/tally/live.tar.zst $PWD /tmp/tally/live.log"
vng --run ~/kernel/linux-6.18.67 --user root --rwdir /tmp/tally \
  --append kasan_multi_shot --append printk.devkmsg=on \
  --exec "netlinker-c/tests/module/debug/canary.sh $HOME/kernel/linux-6.18.67 /tmp/tally /tmp/tally/canary.log"
```
