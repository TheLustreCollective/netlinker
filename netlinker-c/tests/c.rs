mod spec;

use netlinker_c::{Builder, Error, Output, Source, configure};
use netlinker_fixtures::scratch;
use proptest::{
    collection::vec,
    option,
    prelude::*,
    sample::{Index, select},
    test_runner::Config,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use test_case::test_case;

const FLAGS: [&str; 7] = [
    "-fsyntax-only",
    "-pedantic",
    "-Wall",
    "-Wextra",
    "-Werror",
    "-x",
    "c",
];

const STANDARDS: [&str; 3] = ["-std=c99", "-std=gnu11", "-std=c23"];

fn start(compiler: &str, path: &Path, args: &[&str]) -> Child {
    Command::new(compiler)
        .args(FLAGS)
        .args(args)
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("the C compiler `{compiler}` does not run on this host: {e}"))
}

fn finish(x: Child) -> (bool, String) {
    let x = x.wait_with_output().expect("the compiler ends");

    (
        x.status.success(),
        String::from_utf8_lossy(&x.stderr).into_owned(),
    )
}

fn compile(compiler: &str, path: &Path, args: &[&str]) -> (bool, String) {
    finish(start(compiler, path, args))
}

fn write(dir: &Path, files: &[(String, String)]) {
    for (path, text) in files {
        let path = dir.join(path);

        fs::create_dir_all(path.parent().expect("a parent directory"))
            .expect("a scratch directory");
        fs::write(path, text).expect("a scratch file");
    }
}

#[test]
fn the_uapi_header_is_valid_c() {
    let source = Source::parse("tests/sample.yaml", include_str!("sample.yaml")).unwrap();

    let header = configure()
        .kernel_doc(true)
        .generate(&source, Output::Uapi)
        .unwrap();

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sample.h");

    fs::write(&path, header).unwrap();

    assert_eq!(compile("cc", &path, &["-std=c99"]), (true, String::new()));
}

const NETLINK: &str = "#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

void *memset(void *s, int c, size_t n);

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef uint64_t u64;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;
typedef int64_t s64;
typedef uint16_t __be16;
typedef uint32_t __be32;

#define U8_MAX UINT8_MAX
#define U16_MAX UINT16_MAX
#define U32_MAX UINT32_MAX
#define U64_MAX UINT64_MAX
#define S8_MIN INT8_MIN
#define S8_MAX INT8_MAX
#define S16_MIN INT16_MIN
#define S16_MAX INT16_MAX
#define S32_MIN INT32_MIN
#define S32_MAX INT32_MAX
#define S64_MIN INT64_MIN
#define S64_MAX INT64_MAX

struct netlink_range_validation {
\tuint64_t min;
\tuint64_t max;
};

struct netlink_range_validation_signed {
\tint64_t min;
\tint64_t max;
};

struct nla_policy {
\tint type;
\tint len;
\tint min;
\tint max;
\tunsigned long mask;
\tconst struct nla_policy *nested;
\tconst struct netlink_range_validation *range;
\tconst struct netlink_range_validation_signed *range_signed;
};

enum {
\tNLA_UNSPEC,
\tNLA_U8,
\tNLA_U16,
\tNLA_U32,
\tNLA_U64,
\tNLA_S8,
\tNLA_S16,
\tNLA_S32,
\tNLA_S64,
\tNLA_UINT,
\tNLA_SINT,
\tNLA_BE16,
\tNLA_BE32,
\tNLA_FLAG,
\tNLA_NUL_STRING,
\tNLA_BINARY,
\tNLA_NESTED,
};

#define NLA_POLICY_NESTED(p) { .type = NLA_NESTED, .nested = p }
#define NLA_POLICY_MIN(t, n) { .type = t, .min = n }
#define NLA_POLICY_MAX(t, n) { .type = t, .max = n }
#define NLA_POLICY_RANGE(t, a, b) { .type = t, .min = a, .max = b }
#define NLA_POLICY_FULL_RANGE(t, r) { .type = t, .range = r }
#define NLA_POLICY_FULL_RANGE_SIGNED(t, r) { .type = t, .range_signed = r }
#define NLA_POLICY_MASK(t, m) { .type = t, .mask = m }
#define NLA_POLICY_MIN_LEN(n) { .type = NLA_BINARY, .min = n }
#define NLA_POLICY_EXACT_LEN(n) { .type = NLA_BINARY, .min = n, .max = n }

#define NLA_F_NESTED (1 << 15)
#define EINVAL 22

struct nlattr {
\tu16 nla_len;
\tu16 nla_type;
};

struct nlmsghdr;
struct netlink_ext_ack;

#define NL_SET_BAD_ATTR(extack, attr) ((void)(extack), (void)(attr))
#define NL_SET_ERR_MSG(extack, msg) ((void)(extack), (void)(msg))
#define nla_for_each_attr(pos, head, len, rem) \\
\tfor (pos = head, rem = len; nla_ok(pos, rem); pos = nla_next(pos, &(rem)))

int nla_type(const struct nlattr *nla);
void *nla_data(const struct nlattr *nla);
int nla_len(const struct nlattr *nla);
int nla_ok(const struct nlattr *nla, int remaining);
struct nlattr *nla_next(const struct nlattr *nla, int *remaining);
struct nlattr *nlmsg_attrdata(const struct nlmsghdr *nlh, int hdrlen);
int nlmsg_attrlen(const struct nlmsghdr *nlh, int hdrlen);
int nlmsg_parse(const struct nlmsghdr *nlh, int hdrlen, struct nlattr *tb[], int maxtype,
\tconst struct nla_policy *policy, struct netlink_ext_ack *extack);
int nla_parse_nested(struct nlattr *tb[], int maxtype, const struct nlattr *nla,
\tconst struct nla_policy *policy, struct netlink_ext_ack *extack);
u8 nla_get_u8(const struct nlattr *nla);
u16 nla_get_u16(const struct nlattr *nla);
u32 nla_get_u32(const struct nlattr *nla);
u64 nla_get_u64(const struct nlattr *nla);
s8 nla_get_s8(const struct nlattr *nla);
s16 nla_get_s16(const struct nlattr *nla);
s32 nla_get_s32(const struct nlattr *nla);
s64 nla_get_s64(const struct nlattr *nla);
u64 nla_get_uint(const struct nlattr *nla);
s64 nla_get_sint(const struct nlattr *nla);
__be16 nla_get_be16(const struct nlattr *nla);
__be32 nla_get_be32(const struct nlattr *nla);
u16 be16_to_cpu(__be16 x);
u32 be32_to_cpu(__be32 x);
";

const GENETLINK: &str = "#pragma once

#include <net/netlink.h>

struct sk_buff;
struct genl_info;
struct netlink_callback;
struct module;

#define THIS_MODULE ((struct module *)0)
#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))

#define GENL_HDRLEN 4
#define GENL_ADMIN_PERM 1
#define GENL_UNS_ADMIN_PERM 2
#define GENL_DONT_VALIDATE_STRICT 1
#define GENL_DONT_VALIDATE_DUMP 2
#define GENL_DONT_VALIDATE_DUMP_STRICT 4
#define GENL_CMD_CAP_DO 2
#define GENL_CMD_CAP_DUMP 4

struct genl_split_ops {
\tint (*pre_doit)(const struct genl_split_ops *ops, struct sk_buff *skb, struct genl_info *info);
\tint (*doit)(struct sk_buff *skb, struct genl_info *info);
\tvoid (*post_doit)(const struct genl_split_ops *ops, struct sk_buff *skb, struct genl_info *info);
\tint (*start)(struct netlink_callback *cb);
\tint (*dumpit)(struct sk_buff *skb, struct netlink_callback *cb);
\tint (*done)(struct netlink_callback *cb);
\tconst struct nla_policy *policy;
\tunsigned int maxattr;
\tunsigned char cmd;
\tunsigned char flags;
\tunsigned char validate;
};

struct genl_ops {
\tint (*doit)(struct sk_buff *skb, struct genl_info *info);
\tint (*start)(struct netlink_callback *cb);
\tint (*dumpit)(struct sk_buff *skb, struct netlink_callback *cb);
\tint (*done)(struct netlink_callback *cb);
\tunsigned char cmd;
\tunsigned char flags;
#ifdef HAVE_GENL_VALIDATE
\tunsigned char validate;
#endif
};

struct genl_family {
\tchar name[16];
\tunsigned int version;
\tstruct module *module;
\tbool netnsok;
\tbool parallel_ops;
\tconst struct genl_ops *ops;
\tunsigned char n_ops;
\tconst struct genl_split_ops *split_ops;
\tunsigned char n_split_ops;
#ifdef HAVE_GENL_RESV_START_OP
\tunsigned char resv_start_op;
#endif
};
";

const DEFINES: [&str; 3] = [
    "-DHAVE_GENL_VALIDATE",
    "-DHAVE_GENL_RESV_START_OP",
    "-DHAVE_GENL_SPLIT_OPS",
];

fn stubs() -> Vec<(String, String)> {
    vec![
        ("net/netlink.h".to_owned(), NETLINK.to_owned()),
        ("net/genetlink.h".to_owned(), GENETLINK.to_owned()),
    ]
}

fn module(family: &str) -> String {
    let handlers = family.lines().filter_map(|x| {
        let prototype = x.strip_prefix("static int ")?.strip_suffix(");")?;

        let second = match prototype.contains("genl_info") {
            true => "info",
            false => "cb",
        };

        Some(format!(
            "\nstatic int {prototype})\n{{\n\treturn skb == NULL && {second} == NULL;\n}}\n"
        ))
    });

    let record = family.lines().find_map(|x| {
        x.strip_prefix("static struct genl_family ")?
            .strip_suffix(";")
    });

    let uses = record.map(|x| {
        format!(
            "\nunsigned int n_ops(void);\n\nunsigned int n_ops(void)\n{{\n\treturn {x}.n_ops;\n}}\n"
        )
    });

    ["#include <family.h>\n".to_owned()]
        .into_iter()
        .chain(handlers)
        .chain(uses)
        .collect()
}

type Prefix = fn(Builder) -> Builder;

#[test_case("with-guards", &DEFINES, |b| b, "linux/relay.h" ; "with the guard macros defined")]
#[test_case("without-guards", &[], |b| b, "linux/relay.h" ; "without the guard macros")]
#[test_case("with-prefix", &DEFINES, |b| b.kernel_include_prefix("uapi/"), "uapi/linux/relay.h" ; "with the uapi header below a kernel include prefix")]
#[test_case("with-split-ops", &DEFINES, |b| b.split_ops(true), "linux/relay.h" ; "with split ops")]
#[test_case("with-split-guard", &DEFINES, |b| b.split_ops_guard("HAVE_GENL_SPLIT_OPS"), "linux/relay.h" ; "with the split ops guard defined")]
#[test_case("without-split-guard", &[], |b| b.split_ops_guard("HAVE_GENL_SPLIT_OPS"), "linux/relay.h" ; "with the split ops guard not defined")]
fn the_family_header_is_valid_c(name: &str, defines: &[&str], prefix: Prefix, uapi: &str) {
    let text = include_str!("kernel.yaml");
    let source = Source::parse("tests/kernel.yaml", text).expect("a valid spec");

    let builder = prefix(
        configure()
            .validate_guard("HAVE_GENL_VALIDATE")
            .resv_start_op_guard("HAVE_GENL_RESV_START_OP")
            .parallel_ops(true)
            .netnsok(true),
    );

    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), name);

    let family = builder
        .generate(&source, Output::Family)
        .expect("a family header");

    let files: Vec<_> = stubs()
        .into_iter()
        .chain([
            (
                "relay/hooks.h".to_owned(),
                hooks(&["relay_walk_start", "relay_walk_done"]),
            ),
            (
                uapi.to_owned(),
                builder
                    .generate(&source, Output::Uapi)
                    .expect("a uapi header"),
            ),
            ("module.c".to_owned(), module(&family)),
            ("family.h".to_owned(), family),
        ])
        .collect();

    write(&dir, &files);

    let include = format!("-I{}", dir.display());

    let args: Vec<&str> = ["-std=c99", include.as_str()]
        .into_iter()
        .chain(defines.iter().copied())
        .collect();

    assert_eq!(
        compile("cc", &dir.join("module.c"), &args),
        (true, String::new())
    );
}

const SPLIT_HOOKS: &str = "#pragma once

struct genl_split_ops;
struct sk_buff;
struct genl_info;
struct netlink_callback;

int ledger_lock(const struct genl_split_ops *ops, struct sk_buff *skb, struct genl_info *info);
void ledger_unlock(const struct genl_split_ops *ops, struct sk_buff *skb, struct genl_info *info);
int ledger_walk_start(struct netlink_callback *cb);
int ledger_walk_done(struct netlink_callback *cb);
";

#[test]
fn the_split_table_with_hooks_on_a_do_is_valid_c() {
    let source =
        Source::parse("tests/split.yaml", include_str!("split.yaml")).expect("a valid spec");

    let builder = configure().split_ops(true);

    let family = builder
        .generate(&source, Output::Family)
        .expect("a family header");

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("split");

    let files: Vec<_> = stubs()
        .into_iter()
        .chain([
            ("ledger/hooks.h".to_owned(), SPLIT_HOOKS.to_owned()),
            (
                "linux/ledger.h".to_owned(),
                builder
                    .generate(&source, Output::Uapi)
                    .expect("a uapi header"),
            ),
            ("module.c".to_owned(), module(&family)),
            ("family.h".to_owned(), family),
        ])
        .collect();

    write(&dir, &files);

    let include = format!("-I{}", dir.display());

    let args: Vec<&str> = ["-std=c99", include.as_str()]
        .into_iter()
        .chain(DEFINES)
        .collect();

    assert_eq!(
        compile("cc", &dir.join("module.c"), &args),
        (true, String::new())
    );
}

fn span(x: Output, main: &str, name: &str) -> PathBuf {
    let source = Source::parse("tests/span.yaml", include_str!("span.yaml")).expect("a valid spec");

    let header = configure().generate(&source, x).expect("a header");

    let unit = match x {
        Output::Family => module(&header),
        _ => "#include <header.h>\n".to_owned(),
    };

    let header_name = match x {
        Output::Family => "family.h",
        _ => "header.h",
    };

    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), name);

    let files: Vec<_> = stubs()
        .into_iter()
        .chain([
            (
                "linux/span.h".to_owned(),
                configure()
                    .generate(&source, Output::Uapi)
                    .expect("a uapi header"),
            ),
            (
                "netlinker.h".to_owned(),
                configure().runtime().expect("a runtime header"),
            ),
            (header_name.to_owned(), header),
            (main.to_owned(), unit),
        ])
        .collect();

    write(&dir, &files);

    dir
}

#[test]
fn a_c_program_prints_the_name_of_each_enum_entry_and_null_for_a_value_with_none() {
    let source =
        Source::parse("tests/names.yaml", include_str!("names.yaml")).expect("a valid spec");

    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), "names");

    let files = [
        (
            "linux/names.h".to_owned(),
            configure()
                .generate(&source, Output::Uapi)
                .expect("a uapi header"),
        ),
        (
            "netlinker.h".to_owned(),
            configure().runtime().expect("a runtime header"),
        ),
        (
            "names.h".to_owned(),
            configure()
                .generate(&source, Output::User)
                .expect("a user header"),
        ),
        (
            "main.c".to_owned(),
            include_str!("drivers/names.c").to_owned(),
        ),
    ];

    write(&dir, &files);

    let program = dir.join("names");

    let built = Command::new("cc")
        .args(FLAGS.iter().filter(|x| **x != "-fsyntax-only"))
        .args(["-std=c99", LIBNL[0], &format!("-I{}", dir.display()), "-o"])
        .arg(&program)
        .arg(dir.join("main.c"))
        .status()
        .is_ok_and(|x| x.success());

    let printed = built
        .then(|| Command::new(&program).output().ok())
        .flatten()
        .map(|x| String::from_utf8_lossy(&x.stdout).into_owned());

    assert_eq!(
        printed.as_deref(),
        Some("up\ngoing-down\ngoing-down\ndormant\nno entry\nonly\nno entry\n")
    );
}

#[test_case(Output::Policy, "policy.c", &[] ; "the policy header")]
#[test_case(Output::Family, "module.c", &DEFINES ; "the family header")]
#[test_case(Output::User, "user.c", &LIBNL ; "the user header")]
fn a_header_with_both_range_records_is_valid_c(x: Output, main: &str, flags: &[&str]) {
    let dir = span(x, main, &format!("span-{main}"));

    let include = format!("-I{}", dir.display());

    let args: Vec<&str> = ["-std=c99", include.as_str()]
        .into_iter()
        .chain(flags.iter().copied())
        .collect();

    assert_eq!(compile("cc", &dir.join(main), &args), (true, String::new()));
}

const OLD_KERNEL_ON_32_BITS: [&str; 4] = [
    "--target=i386-unknown-linux-gnu",
    "-ffreestanding",
    "-std=gnu89",
    "-Wno-pedantic",
];

#[test]
fn the_range_records_are_valid_gnu89_with_a_32_bit_long() {
    let dir = span(Output::Policy, "policy.c", "span-gnu89");

    let include = format!("-I{}", dir.display());

    let args: Vec<&str> = OLD_KERNEL_ON_32_BITS
        .into_iter()
        .chain([include.as_str()])
        .collect();

    assert_eq!(
        compile("clang", &dir.join("policy.c"), &args),
        (true, String::new())
    );
}

fn hooks(names: &[&str]) -> String {
    ["#pragma once\n\nstruct netlink_callback;\n".to_owned()]
        .into_iter()
        .chain(
            names
                .iter()
                .map(|x| x.replace('-', "_"))
                .map(|x| format!("\nint {x}(struct netlink_callback *cb);\n")),
        )
        .collect()
}

const KEYWORDS: [&str; 62] = [
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_BitInt",
    "_Bool",
    "_Complex",
    "_Decimal128",
    "_Decimal32",
    "_Decimal64",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "__attribute__",
    "__int128",
    "alignas",
    "alignof",
    "asm",
    "auto",
    "bool",
    "break",
    "case",
    "char",
    "const",
    "constexpr",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "false",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "nullptr",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "struct",
    "switch",
    "thread_local",
    "true",
    "typedef",
    "typeof",
    "typeof_unqual",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
];

const KEYWORD_SPEC: &str = "name: tiny
doc: A tiny family.
definitions:
  - { name: perm, type: enum, entries: [ read ] }
attribute-sets:
  - name: tiny
    enum-name: SET
    attributes:
      - { name: id, type: u32 }
operations:
  enum-name: COMMANDS
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }
    - { name: walk, doc: Walk., dump: { pre: PRE, post: POST } }
";

fn in_place(from: &str, to: &str) -> Option<String> {
    Some(KEYWORD_SPEC.replacen(from, to, 1))
}

fn definition(word: &str) -> Option<String> {
    let (family, definition) = word
        .rsplit_once('_')
        .filter(|(a, b)| !a.is_empty() && !b.is_empty())?;

    Some(
        KEYWORD_SPEC
            .replacen("name: tiny", &format!("name: {family}"), 1)
            .replacen("name: perm", &format!("name: {definition}"), 1),
    )
}

#[test_case(Output::Uapi, |x| in_place("SET", x) ; "the enum tag of an attribute set")]
#[test_case(Output::Uapi, |x| in_place("COMMANDS", x) ; "the enum tag of the commands")]
#[test_case(Output::Uapi, definition ; "the enum tag of a definition")]
#[test_case(Output::Family, |x| in_place("PRE", x) ; "the start function of a dump")]
#[test_case(Output::Family, |x| in_place("POST", x) ; "the done function of a dump")]
fn each_keyword_or_reserved_word_as_a_whole_c_name_is_refused(
    x: Output,
    spec: fn(&str) -> Option<String>,
) {
    let accepted: Vec<(&str, String)> = KEYWORDS
        .iter()
        .filter_map(|word| Some((*word, spec(word)?)))
        .filter(|(_, text)| {
            let generated = spec::generate(&configure(), "tiny.yaml", text, x);

            !matches!(
                generated,
                Err(Error::Keyword { .. } | Error::Reserved { .. })
            )
        })
        .collect();

    assert_eq!(accepted, vec![]);
}

#[test]
fn clang_refuses_each_keyword_as_an_enum_tag_under_one_standard_at_least() {
    let dir = scratch(env!("CARGO_TARGET_TMPDIR"), "keywords");

    let accepted: Vec<&str> = KEYWORDS
        .iter()
        .copied()
        .filter(|word| {
            let path = dir.join(format!("{word}.c"));

            fs::write(&path, format!("enum {word} {{ X }};\n")).expect("a scratch file");

            let children: Vec<Child> = STANDARDS
                .iter()
                .map(|std| start("clang", &path, &[std]))
                .collect();

            let results: Vec<(bool, String)> = children.into_iter().map(finish).collect();

            results.iter().all(|(ok, _)| *ok)
        })
        .collect();

    assert_eq!(accepted, Vec::<&str>::new());
}

const PLAIN: [&str; 32] = [
    "get", "set", "id", "value", "walk", "item", "level", "relay", "mode", "port", "count",
    "stats", "peer", "addr", "link", "route", "queue", "table", "entry", "group", "key", "flag",
    "mask", "state", "event", "reset", "dump", "list", "path", "node", "zone", "rate",
];

const GNU: [&str; 7] = [
    "asm",
    "typeof",
    "__attribute__",
    "__int128",
    "_BitInt",
    "_Float128",
    "__func__",
];

const SHAPES: [&str; 9] = [
    "get-id", "9get", "_get", "x", "X", "GET", "Get", "gEt", "get_id",
];

const LONG: [&str; 2] = ["walk-relay-port", "walk-relay-ports"];

fn family() -> impl Strategy<Value = &'static str> {
    prop_oneof![30 => name(), 1 => select(&LONG[..])]
}

const CONTROL: [&str; 2] = ["\0", "a\x01b"];

const DOCS: [&str; 14] = [
    "A plain doc.",
    "a\x0cb",
    "a\rb",
    "*/",
    "/*",
    "*",
    "/",
    "ends with \\",
    "??/",
    "a \"quote\"",
    "100%",
    "Größe",
    "naïve",
    "\\",
];

const SEPARATORS: [&str; 3] = ["", " ", "\n"];

const TYPES: [&str; 14] = [
    "u8", "u16", "u32", "u64", "s8", "s16", "s32", "s64", "uint", "sint", "flag", "string",
    "binary", "nest",
];

const FILLER: [&str; 2] = ["pad", "unused"];

fn kind() -> impl Strategy<Value = &'static str> {
    prop_oneof![7 => select(&TYPES[..]), 1 => select(&FILLER[..])]
}

const CHECKS: [&str; 20] = [
    "{ max: 3 }",
    "{ min: -2, max: 5 }",
    "{ min: 1 }",
    "{ max: 100000 }",
    "{ min: -100000 }",
    "{ min: -5, max: 5000000000 }",
    "{ min: -9223372036854775808 }",
    "{ max: 9223372036854775807 }",
    "{ max: u8-max }",
    "{ min: s8-min, max: s16-max }",
    "{ max: u32-max }",
    "{ min: s32-min }",
    "{ min: u64-min, max: u64-max }",
    "{ min: s64-min, max: s64-max }",
    "{ max-len: 16 }",
    "{ min-len: 2, max-len: 8 }",
    "{ min-len: 2 }",
    "{ exact-len: 4 }",
    "{ flags-mask: @ }",
    "{ max: @ }",
];

const INTS: [i64; 7] = [0, 1, -1, 32_767, -32_768, 2_147_483_647, 4_294_967_296];

fn name() -> impl Strategy<Value = &'static str> + Clone {
    prop_oneof![
        60 => select(&PLAIN[..]),
        1 => select(&KEYWORDS[..]),
        1 => select(&GNU[..]),
        2 => select(&SHAPES[..]),
    ]
}

fn doc() -> impl Strategy<Value = String> + Clone {
    let part = prop_oneof![150 => select(&DOCS[..]), 1 => select(&CONTROL[..])];

    (vec(part, 1..4), select(&SEPARATORS[..])).prop_map(|(xs, x)| xs.join(x))
}

fn quoted(x: &str) -> String {
    let body: String = x
        .chars()
        .map(|c| match c {
            '\\' | '"' => format!("\\{c}"),
            c if c.is_ascii_control() => format!("\\x{:02x}", u32::from(c)),
            c => c.to_string(),
        })
        .collect();

    format!("\"{body}\"")
}

#[derive(Clone, Debug)]
struct Definition {
    name: &'static str,
    kind: Index,
    entries: Vec<(&'static str, Option<String>)>,
    render_max: bool,
    value: i64,
    text: String,
    doc: Option<String>,
}

fn definitions() -> impl Strategy<Value = Vec<Definition>> {
    let one = (
        name(),
        any::<Index>(),
        vec((name(), option::of(doc())), 1..4),
        any::<bool>(),
        select(&INTS[..]),
        doc(),
        option::of(doc()),
    )
        .prop_map(
            |(name, kind, entries, render_max, value, text, doc)| Definition {
                name,
                kind,
                entries,
                render_max,
                value,
                text,
                doc,
            },
        );

    vec(one, 0..3)
}

impl Definition {
    fn yaml(&self) -> String {
        let doc = self
            .doc
            .as_deref()
            .map(|x| format!(", doc: {}", quoted(x)))
            .unwrap_or_default();

        let entries = || {
            self.entries
                .iter()
                .map(|(name, doc)| match doc {
                    Some(doc) => format!("{{ name: {}, doc: {} }}", quoted(name), quoted(doc)),
                    None => quoted(name),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };

        let body = match self.kind.index(4) {
            0 => format!("type: const, value: {}", self.value),
            1 => format!("type: const, value: {}", quoted(&self.text)),
            2 => format!(
                "type: enum, entries: [ {} ], render-max: {}",
                entries(),
                self.render_max
            ),
            _ => format!("type: flags, entries: [ {} ]", entries()),
        };

        format!("  - {{ name: {}, {body}{doc} }}\n", quoted(self.name))
    }
}

#[derive(Clone, Debug)]
struct Attribute {
    name: &'static str,
    kind: &'static str,
    nest: Index,
    check: Option<(&'static str, Index)>,
    big: bool,
    multi: bool,
    doc: Option<String>,
}

fn attribute(kind: impl Strategy<Value = &'static str>) -> impl Strategy<Value = Attribute> {
    (
        name(),
        kind,
        any::<Index>(),
        option::of((select(&CHECKS[..]), any::<Index>())),
        any::<bool>(),
        any::<bool>(),
        option::of(doc()),
    )
        .prop_map(|(name, kind, nest, check, big, multi, doc)| Attribute {
            name,
            kind,
            nest,
            check,
            big,
            multi,
            doc,
        })
}

#[derive(Clone, Debug)]
struct Set {
    name: &'static str,
    prefix: Option<&'static str>,
    tag: Option<&'static str>,
    doc: Option<String>,
    attributes: Vec<Attribute>,
}

fn sets() -> impl Strategy<Value = Vec<Set>> {
    let one = (
        name(),
        option::of(name()),
        option::of(name()),
        option::of(doc()),
        vec(attribute(kind()), 1..4),
    )
        .prop_map(|(name, prefix, tag, doc, attributes)| Set {
            name,
            prefix,
            tag,
            doc,
            attributes,
        });

    vec(one, 1..3)
}

#[derive(Clone, Debug)]
struct Dump {
    request: Vec<Index>,
    pre: Option<&'static str>,
    post: Option<&'static str>,
    unvalidated: bool,
}

#[derive(Clone, Debug)]
struct Operation {
    name: &'static str,
    doc: String,
    set: Index,
    r#do: Option<Vec<Index>>,
    dump: Option<Dump>,
    reply: Vec<Index>,
    admin: bool,
    repeat: bool,
    event: Option<Vec<Index>>,
}

fn operations() -> impl Strategy<Value = Vec<Operation>> {
    let dump = (
        vec(any::<Index>(), 0..3),
        option::of(name()),
        option::of(name()),
        prop::bool::weighted(0.9),
    )
        .prop_map(|(request, pre, post, unvalidated)| Dump {
            request,
            pre,
            post,
            unvalidated,
        });

    let one = (
        name(),
        doc(),
        any::<Index>(),
        option::of(vec(any::<Index>(), 0..3)),
        option::of(dump),
        vec(any::<Index>(), 0..3),
        any::<bool>(),
        prop::bool::weighted(0.05),
        option::weighted(0.2, vec(any::<Index>(), 0..3)),
    )
        .prop_map(
            |(name, doc, set, r#do, dump, reply, admin, repeat, event)| Operation {
                name,
                doc,
                set,
                r#do,
                dump,
                reply,
                admin,
                repeat,
                event,
            },
        );

    vec(one, 1..4)
}

#[derive(Clone, Debug)]
struct Spec {
    name: &'static str,
    doc: String,
    header: Option<&'static str>,
    definitions: Vec<Definition>,
    sets: Vec<Set>,
    prefix: Option<&'static str>,
    tag: Option<&'static str>,
    operations: Vec<Operation>,
    headers: Vec<&'static str>,
    guards: (Option<&'static str>, Option<&'static str>),
    parallel_ops: bool,
    netnsok: bool,
    split: u8,
}

fn spec() -> impl Strategy<Value = Spec> {
    (
        family(),
        doc(),
        option::of(name()),
        definitions(),
        sets(),
        option::of(name()),
        option::of(name()),
        operations(),
        vec(name(), 0..2),
        (option::of(name()), option::of(name())),
        (any::<bool>(), any::<bool>(), 0..3_u8),
    )
        .prop_map(
            |(
                name,
                doc,
                header,
                definitions,
                sets,
                prefix,
                tag,
                operations,
                headers,
                guards,
                (parallel_ops, netnsok, split),
            )| Spec {
                name,
                doc,
                header,
                definitions,
                sets,
                prefix,
                tag,
                operations,
                headers,
                guards,
                parallel_ops,
                netnsok,
                split,
            },
        )
}

fn attributes(set: &Set, picks: &[Index], repeat: bool) -> String {
    let mut seen = BTreeSet::new();

    picks
        .iter()
        .map(|x| x.get(&set.attributes).name)
        .filter(|x| repeat || seen.insert(*x))
        .map(quoted)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Spec {
    fn hooks(&self) -> Vec<&'static str> {
        self.operations
            .iter()
            .filter(|x| x.event.is_none())
            .filter_map(|x| x.dump.as_ref())
            .flat_map(|x| [x.pre, x.post])
            .flatten()
            .collect()
    }

    fn uapi_header(&self) -> String {
        format!("linux/{}.h", self.header.unwrap_or(self.name))
    }

    fn kernel_headers(&self) -> Vec<String> {
        let hooks = (!self.hooks().is_empty()).then(|| "hooks/all.h".to_owned());

        self.headers
            .iter()
            .map(|x| format!("hooks/{x}.h"))
            .chain(hooks)
            .collect()
    }

    fn attribute(&self, x: &Attribute) -> String {
        let names: Vec<&str> = self.definitions.iter().map(|x| x.name).collect();

        let mut line = format!("      - {{ name: {}, type: {}", quoted(x.name), x.kind);

        if x.kind == "nest" {
            let sets: Vec<&str> = self.sets.iter().map(|x| x.name).collect();

            line += &format!(", nested-attributes: {}", quoted(x.nest.get::<&str>(&sets)));
        }

        if x.big && ["u16", "u32"].contains(&x.kind) {
            line += ", byte-order: big-endian";
        }

        if x.multi {
            line += ", multi-attr: true";
        }

        if let Some((check, pick)) = x.check {
            let target = match names.is_empty() {
                true => x.name,
                false => *pick.get(&names),
            };

            line += &format!(", checks: {}", check.replace('@', &quoted(target)));
        }

        if let Some(doc) = &x.doc {
            line += &format!(", doc: {}", quoted(doc));
        }

        line + " }\n"
    }

    fn operation(&self, x: &Operation) -> String {
        let set = x.set.get(&self.sets);

        let mut text = format!(
            "    - name: {}\n      doc: {}\n      attribute-set: {}\n",
            quoted(x.name),
            quoted(&x.doc),
            quoted(set.name)
        );

        if x.admin {
            text += "      flags: [ admin-perm ]\n";
        }

        let reply = format!(
            "reply: {{ attributes: [ {} ] }}",
            attributes(set, &x.reply, x.repeat)
        );

        if let Some(event) = &x.event {
            return text
                + &format!(
                    "      event: {{ attributes: [ {} ] }}\n",
                    attributes(set, event, x.repeat)
                );
        }

        if let Some(request) = &x.r#do {
            text += &format!(
                "      do: {{ request: {{ attributes: [ {} ] }}, {reply} }}\n",
                attributes(set, request, x.repeat)
            );
        }

        if let Some(dump) = &x.dump {
            if dump.unvalidated {
                text += "      dont-validate: [ dump ]\n";
            }

            text += &format!(
                "      dump:\n        request: {{ attributes: [ {} ] }}\n        {reply}\n",
                attributes(set, &dump.request, x.repeat)
            );

            for (key, hook) in [("pre", dump.pre), ("post", dump.post)] {
                if let Some(hook) = hook {
                    text += &format!("        {key}: {}\n", quoted(hook));
                }
            }
        }

        text
    }

    fn yaml(&self) -> String {
        let mut text = format!("name: {}\ndoc: {}\n", quoted(self.name), quoted(&self.doc));

        if self.header.is_some() {
            text += &format!("uapi-header: {}\n", quoted(&self.uapi_header()));
        }

        let headers = self.kernel_headers();

        if !headers.is_empty() {
            let headers: Vec<String> = headers.iter().map(|x| quoted(x)).collect();

            text += &format!("kernel-family:\n  headers: [ {} ]\n", headers.join(", "));
        }

        if !self.definitions.is_empty() {
            text += "definitions:\n";

            for x in &self.definitions {
                text += &x.yaml();
            }
        }

        text += "attribute-sets:\n";

        for set in &self.sets {
            text += &format!("  - name: {}\n", quoted(set.name));

            for (key, x) in [
                ("name-prefix", set.prefix.map(|x| format!("{x}-"))),
                ("enum-name", set.tag.map(str::to_owned)),
            ] {
                if let Some(x) = x {
                    text += &format!("    {key}: {}\n", quoted(&x));
                }
            }

            if let Some(doc) = &set.doc {
                text += &format!("    doc: {}\n", quoted(doc));
            }

            text += "    attributes:\n";

            for x in &set.attributes {
                text += &self.attribute(x);
            }
        }

        text += "operations:\n";

        for (key, x) in [
            ("name-prefix", self.prefix.map(|x| format!("{x}-"))),
            ("enum-name", self.tag.map(str::to_owned)),
        ] {
            if let Some(x) = x {
                text += &format!("  {key}: {}\n", quoted(&x));
            }
        }

        text += "  list:\n";

        for x in &self.operations {
            text += &self.operation(x);
        }

        text
    }

    fn builder(&self) -> Builder {
        let builder = configure()
            .kernel_doc(true)
            .parallel_ops(self.parallel_ops)
            .netnsok(self.netnsok);

        let builder = match self.guards.0 {
            Some(x) => builder.validate_guard(x),
            None => builder,
        };

        let builder = match self.guards.1 {
            Some(x) => builder.resv_start_op_guard(x),
            None => builder,
        };

        match self.split {
            0 => builder,
            1 => builder.split_ops(true),
            _ => builder.split_ops_guard("HAVE_GENL_SPLIT_OPS"),
        }
    }
}

struct Unit {
    label: &'static str,
    main: &'static str,
    flags: &'static [&'static str],
}

const LIBNL: [&str; 1] = [concat!("-I", env!("CARGO_MANIFEST_DIR"), "/tests/stub")];

const UNITS: [Unit; 4] = [
    Unit {
        label: "uapi",
        main: "uapi.c",
        flags: &[],
    },
    Unit {
        label: "policy",
        main: "policy.c",
        flags: &[],
    },
    Unit {
        label: "family",
        main: "module.c",
        flags: &DEFINES,
    },
    Unit {
        label: "user",
        main: "user.c",
        flags: &LIBNL,
    },
];

fn failures(spec: &Spec) -> Vec<String> {
    let text = spec.yaml();
    let builder = spec.builder();

    let generate = |x| spec::generate(&builder, "arbitrary.yaml", &text, x).ok();

    let Some(uapi) = generate(Output::Uapi) else {
        return vec![];
    };

    let header = spec.uapi_header();

    let units: Vec<(&Unit, Vec<(String, String)>)> = [
        Some(vec![(
            "uapi.c".to_owned(),
            format!("#include <{header}>\n"),
        )]),
        generate(Output::Policy).map(|x| {
            vec![
                ("policy.h".to_owned(), x),
                ("policy.c".to_owned(), "#include <policy.h>\n".to_owned()),
            ]
        }),
        generate(Output::Family).map(|x| {
            vec![
                ("module.c".to_owned(), module(&x)),
                ("family.h".to_owned(), x),
            ]
        }),
        generate(Output::User).map(|x| {
            vec![
                ("user.h".to_owned(), x),
                ("user.c".to_owned(), "#include <user.h>\n".to_owned()),
            ]
        }),
    ]
    .into_iter()
    .zip(&UNITS)
    .filter_map(|(files, unit)| Some((unit, files?)))
    .collect();

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("arbitrary");

    let hooks = hooks(&spec.hooks());

    let files: Vec<(String, String)> = stubs()
        .into_iter()
        .chain(
            spec.kernel_headers()
                .into_iter()
                .map(|x| (x, hooks.clone())),
        )
        .chain([
            (header, uapi),
            (
                "netlinker.h".to_owned(),
                configure().runtime().expect("a runtime header"),
            ),
        ])
        .chain(units.iter().flat_map(|(_, files)| files.clone()))
        .collect();

    fs::remove_dir_all(&dir).ok();

    write(&dir, &files);

    let include = format!("-I{}", dir.display());

    let children: Vec<(String, Child)> = units
        .iter()
        .flat_map(|(unit, _)| {
            STANDARDS.iter().map(|std| {
                let args: Vec<&str> = [*std, include.as_str()]
                    .into_iter()
                    .chain(unit.flags.iter().copied())
                    .collect();

                (
                    format!("{} {std}", unit.label),
                    start("clang", &dir.join(unit.main), &args),
                )
            })
        })
        .collect();

    children
        .into_iter()
        .filter_map(|(label, child)| match finish(child) {
            (true, _) => None,
            (false, message) => Some(format!("{label}:\n{message}")),
        })
        .collect()
}

proptest! {
    #![proptest_config(Config {
        cases: 128,
        failure_persistence: None,
        ..Config::default()
    })]

    #[test]
    fn each_output_of_an_arbitrary_spec_is_an_error_or_valid_c(spec in spec()) {
        prop_assert_eq!(failures(&spec), Vec::<String>::new(), "{}", spec.yaml());
    }
}
