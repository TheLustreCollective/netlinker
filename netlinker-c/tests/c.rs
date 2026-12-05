use netlinker_c::{Output, Source, configure};
use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
};
use test_case::test_case;

const FLAGS: [&str; 8] = [
    "-fsyntax-only",
    "-std=c99",
    "-pedantic",
    "-Wall",
    "-Wextra",
    "-Werror",
    "-x",
    "c",
];

fn compiler() -> bool {
    let found = Command::new("cc").arg("--version").output().is_ok();

    if !found {
        _ = writeln!(
            std::io::stderr(),
            "skipped: no C compiler `cc` on this host"
        );
    }

    found
}

fn compile(path: &Path, args: &[&str]) -> (bool, String) {
    let x = Command::new("cc")
        .args(FLAGS)
        .args(args)
        .arg(path)
        .output()
        .expect("the compiler runs");

    (
        x.status.success(),
        String::from_utf8_lossy(&x.stderr).into_owned(),
    )
}

#[test]
fn the_uapi_header_is_valid_c() {
    if !compiler() {
        return;
    }

    let source = Source::parse("tests/sample.yaml", include_str!("sample.yaml")).unwrap();

    let header = configure()
        .kernel_doc(true)
        .generate(&source, Output::Uapi)
        .unwrap();

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sample.h");

    fs::write(&path, header).unwrap();

    assert_eq!(compile(&path, &[]), (true, String::new()));
}

const NETLINK: &str = "#pragma once

#include <stdbool.h>
#include <stddef.h>

struct nla_policy {
\tint type;
\tint len;
\tconst struct nla_policy *nested;
};

enum { NLA_U32 = 1, NLA_NUL_STRING, NLA_NESTED };

#define NLA_POLICY_NESTED(p) { .type = NLA_NESTED, .nested = p }
";

const GENETLINK: &str = "#pragma once

#include <net/netlink.h>

struct sk_buff;
struct genl_info;
struct netlink_callback;
struct module;

#define THIS_MODULE ((struct module *)0)
#define ARRAY_SIZE(x) (sizeof(x) / sizeof((x)[0]))

#define GENL_ADMIN_PERM 1
#define GENL_UNS_ADMIN_PERM 2
#define GENL_DONT_VALIDATE_STRICT 1
#define GENL_DONT_VALIDATE_DUMP 2
#define GENL_DONT_VALIDATE_DUMP_STRICT 4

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
\tconst char *name;
\tunsigned int version;
\tstruct module *module;
\tbool parallel_ops;
\tconst struct genl_ops *ops;
\tunsigned int n_ops;
#ifdef HAVE_GENL_RESV_START_OP
\tunsigned char resv_start_op;
#endif
};
";

const HOOKS: &str = "int relay_walk_start(struct netlink_callback *cb);
int relay_walk_done(struct netlink_callback *cb);
";

const MODULE: &str = "#include <relay_nl_family.h>

static int relay_nl_reset_doit(struct sk_buff *skb, struct genl_info *info)
{
\treturn skb == NULL && info == NULL;
}

static int relay_nl_walk_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
\treturn skb == NULL && cb == NULL;
}

static int relay_nl_get_doit(struct sk_buff *skb, struct genl_info *info)
{
\treturn skb == NULL && info == NULL;
}

static int relay_nl_get_dumpit(struct sk_buff *skb, struct netlink_callback *cb)
{
\treturn skb == NULL && cb == NULL;
}

unsigned int relay_n_ops(void);

unsigned int relay_n_ops(void)
{
\treturn relay_nl_family.n_ops;
}
";

#[test_case("with-guards", &["-DHAVE_GENL_VALIDATE", "-DHAVE_GENL_RESV_START_OP"] ; "with the guard macros defined")]
#[test_case("without-guards", &[] ; "without the guard macros")]
fn the_family_header_is_valid_c(name: &str, defines: &[&str]) {
    if !compiler() {
        return;
    }

    let text = include_str!("kernel.yaml");
    let source = Source::parse("tests/kernel.yaml", text).expect("a valid spec");

    let builder = configure()
        .validate_guard("HAVE_GENL_VALIDATE")
        .resv_start_op_guard("HAVE_GENL_RESV_START_OP")
        .parallel_ops(true);

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);

    let files = [
        ("net/netlink.h", NETLINK.to_owned()),
        ("net/genetlink.h", GENETLINK.to_owned()),
        ("relay/hooks.h", HOOKS.to_owned()),
        (
            "linux/relay.h",
            builder
                .generate(&source, Output::Uapi)
                .expect("a uapi header"),
        ),
        (
            "relay_nl_family.h",
            builder
                .generate(&source, Output::Family)
                .expect("a family header"),
        ),
        ("module.c", MODULE.to_owned()),
    ];

    for (path, text) in files {
        let path = dir.join(path);

        fs::create_dir_all(path.parent().expect("a parent directory"))
            .expect("a scratch directory");
        fs::write(path, text).expect("a scratch file");
    }

    let include = format!("-I{}", dir.display());

    let args: Vec<&str> = [include.as_str()]
        .into_iter()
        .chain(defines.iter().copied())
        .collect();

    assert_eq!(compile(&dir.join("module.c"), &args), (true, String::new()));
}
