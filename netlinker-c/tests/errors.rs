mod spec;

use netlinker_c::{Error, Output, Source, configure};
use test_case::test_case;

const TINY: &str = "# SPDX-License-Identifier: MIT
name: tiny
doc: A tiny family.
definitions:
  - { name: perm, type: flags, entries: [ read ] }
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
      - { name: name, type: string }
  - name: get
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id, name ] } } }
";

fn generate(text: &str, x: Output) -> Result<String, Error> {
    spec::generate(&configure(), "tiny.yaml", text, x)
}

fn uapi(text: &str) -> Result<String, Error> {
    generate(text, Output::Uapi)
}

#[test_case("doc: A tiny family.", "doc: A tiny family.\nuapi-header: \"linux/x.h>\\nint x;\"", "the spec: `uapi-header` gives the header `linux/x.h>\nint x;`, but only a plain relative path of letters, digits and `. / _ -` is accepted" ; "a header name that adds a line of C")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nuapi-header: /x.h", "the spec: `uapi-header` gives the header `/x.h`, but only a plain relative path of letters, digits and `. / _ -` is accepted" ; "an absolute header name")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nuapi-header: linux/../x.h", "the spec: `uapi-header` gives the header `linux/../x.h`, but only a plain relative path of letters, digits and `. / _ -` is accepted" ; "a header name with a parent part")]
#[test_case("MIT\n", "MIT */ int x; /*\n", "the SPDX line of the spec is `MIT */ int x; /*`, but an SPDX expression has only letters, digits, spaces and `. - + : ( )`" ; "a license that closes the comment")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: greeting, type: const, value: \"a\\nb\" }", "definition `greeting`: a control character in a string is not supported" ; "a string constant with a newline")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nprotocol: genetlink-c", "the protocol level is `genetlink-c`, but only `genetlink` is accepted" ; "another protocol level")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nversion: 2", "the spec: `version` is not part of the plain `genetlink` level" ; "a key of another level")]
#[test_case("{ name: name, type: string }", "{ name: name, type: string, value: 5 }", "attribute set `tiny`: `name` has the value 5, but the plain `genetlink` level gives it 2" ; "a value that makes a gap")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, value: 0 }", "attribute set `tiny`: `id` has the value 0, but the plain `genetlink` level gives it 1" ; "a value of 0")]
#[test_case("{ name: name, type: string }", "{ name: name }", "attribute `tiny.name`: the attribute has no type" ; "an attribute with no type")]
#[test_case("name: tiny", "name: 9tiny", "the spec: `9tiny` cannot be part of a C identifier" ; "a name that is no C identifier")]
#[test_case("entries: [ read ]", "entries: [ read ], render-max: true", "definition `perm`: `render-max` on flags is not supported" ; "a construct that the generator does not support")]
#[test_case("entries: [ read ]", "entries: [ { name: read, value: 31 } ]", "definition `perm`: a flag bit is 31, outside 0..=30" ; "a flag bit out of range")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nprotocol: genetlink-legacy", "the protocol level is `genetlink-legacy`, but only `genetlink` is accepted" ; "the legacy level")]
#[test_case("operations:", "mcast-groups: { list: [ { name: m, c-define-name: x } ] }\noperations:", "multicast group `m`: `c-define-name` is not part of the plain `genetlink` level" ; "a key of a multicast group")]
#[test_case("entries: [ read ]", "entries: [ read ], name-prefix: p-", "definition `perm`: `name-prefix` is not part of the plain `genetlink` level" ; "a key of a definition")]
#[test_case("  - name: tiny\n", "  - name: tiny\n    attr-cnt-name: x\n", "attribute set `tiny`: `attr-cnt-name` is not part of the plain `genetlink` level" ; "a key of a set")]
#[test_case("{ name: name, type: string }", "{ name: name, type: string, checks: { unterminated-ok: true } }", "attribute `tiny.name`: `checks: unterminated-ok` is not part of the plain `genetlink` level" ; "a key of an attribute")]
#[test_case("operations:\n  list:", "operations:\n  enum-model: directional\n  list:", "the operations: `enum-model: directional` is not part of the plain `genetlink` level" ; "a key of the operations")]
#[test_case("{ name: get, doc: Get.,", "{ name: get, doc: Get., value: 3,", "the operations: `get` has the value 3, but the plain `genetlink` level gives it 1" ; "an operation value that makes a gap")]
#[test_case("{ name: id, type: u32 }", "{ name: i.d, type: u32 }", "attribute `tiny.i.d`: `i.d` cannot be part of a C identifier" ; "a name with a dot")]
#[test_case("entries: [ read ]", "entries: [ read ], header: linux/x.h", "definition `perm`: a definition with a `header` is not supported" ; "a definition from a header")]
#[test_case("entries: [ read ]", "entries: [ read ], scope: kernel", "definition `perm`: a definition out of the uAPI scope is not supported" ; "a definition of the kernel scope")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: const }", "definition `perm`: a `const` with no `value` is not supported" ; "a const with no value")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: enum, entries: [] }", "definition `perm`: an enum with no entries is not supported" ; "an enum with no entries")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: enum, value-start: one, entries: [ a ] }", "definition `perm`: a named `value-start` is not supported" ; "a named value start")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: enum, entries: [ { name: a, value: 4294967296 } ] }", "definition `perm`: an entry value is 4294967296, outside -2147483648..=2147483647" ; "an entry value out of range")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: flags, entries: [ foo-bar, foo_bar ] }", "entry `perm.foo-bar` and entry `perm.foo_bar` give the same C name `TINY_PERM_FOO_BAR`" ; "two entries with one C name")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: enum, entries: [ max ], render-max: true }", "entry `perm.max` and the max of definition `perm` give the same C name `TINY_PERM_MAX`" ; "an entry with the name of the max")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: family-name, type: const, value: 1 }", "the family `tiny` and definition `family-name` give the same C name `TINY_FAMILY_NAME`" ; "a constant with the name of a family macro")]
#[test_case("  - name: get\n    attributes:\n      - { name: id, type: u32 }\n", "  - name: get\n    name-prefix: _uapi-linux-tiny-\n    attributes:\n      - { name: h, type: u32 }\n", "attribute `get.h`: the C name `_UAPI_LINUX_TINY_H` starts with `_`, and C keeps these names at file scope; choose another name" ; "an attribute with the name of the include guard")]
#[test_case("  - name: get\n    attributes:\n      - { name: id, type: u32 }\n", "  - name: get\n    enum-name: tiny-perm\n    attributes:\n      - { name: id, type: u32 }\n", "definition `perm` and attribute set `get` give the same C name `tiny_perm`" ; "two enums with one tag")]
#[test_case("tiny\ndoc: A tiny family.\ndefinitions:\n  - { name: perm, type: flags, entries: [ read ] }", "X\ndoc: A tiny family.\ndefinitions:\n  - { name: get, type: const, value: 0 }\n  - { name: GET, type: enum, entries: [ get ] }", "definition `get` and definition `GET` give the same C name `X_GET`" ; "an enum tag with the name of a constant")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: enum, entries: [ { name: top, value: 2147483647 } ], render-max: true }", "definition `perm`: the count after the last entry is 2147483648, outside -2147483648..=2147483647" ; "a count out of range")]
#[test_case("  - name: get\n    attributes:\n      - { name: id, type: u32 }\n", "  - name: tiny\n    subset-of: tiny\n    attributes:\n      - { name: id }\n", "attribute sets: attribute set `tiny` occurs more than once" ; "a subset with the name of its base")]
#[test_case("  - name: get\n", "  - { name: get, attributes: [ { name: id, type: u32 } ] }\n  - name: get\n", "attribute sets: attribute set `get` occurs more than once" ; "two attribute sets with one name")]
#[test_case("{ name: name, type: string }", "{ name: id, type: string }", "attribute set `tiny`: attribute `id` occurs more than once" ; "two attributes with one name")]
#[test_case("attribute-set: tiny, do: { request: { attributes: [ id, name ] } } }", "attribute-set: tiny, do: { request: { attributes: [ id, name ] } } }\n    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }", "operations: operation `get` occurs more than once" ; "two operations with one name")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: flags, entries: [ read ] }\n  - { name: perm, type: flags, entries: [ write ] }", "definitions: definition `perm` occurs more than once" ; "two definitions with one name")]
#[test_case("entries: [ read ]", "entries: [ read, read ]", "definition `perm`: entry `read` occurs more than once" ; "two entries with one name")]
#[test_case("operations:", "mcast-groups: { list: [ { name: m }, { name: m } ] }\noperations:", "multicast groups: multicast group `m` occurs more than once" ; "two multicast groups with one name")]
#[test_case("  - name: get\n    attributes:\n      - { name: id, type: u32 }\n", "  - { name: get, subset-of: inner, attributes: [ { name: id } ] }\n  - { name: inner, subset-of: tiny, attributes: [ { name: id } ] }\n", "attribute set `get`: no attribute set `inner`" ; "a subset of a later subset")]
#[test_case("operations:\n  list:", "operations:\n  async-prefix: tiny-ntf-\n  list:", "the operations: a separate enum for notifications is not supported" ; "a separate notification enum")]
#[test_case("  - name: get\n    attributes:", "  - name: get\n    enum-name: int\n    attributes:", "attribute set `get`: the C name `int` is a keyword of C; choose another name" ; "a set enum that is a keyword")]
#[test_case("operations:\n  list:", "operations:\n  enum-name: while\n  list:", "the operations: the C name `while` is a keyword of C; choose another name" ; "a command enum that is a keyword")]
#[test_case("tiny\ndoc: A tiny family.\ndefinitions:\n  - { name: perm", "thread\ndoc: A tiny family.\ndefinitions:\n  - { name: local", "definition `local`: the C name `thread_local` is a keyword of C; choose another name" ; "a definition enum that is a keyword")]
#[test_case("  - name: get\n    attributes:", "  - name: get\n    enum-name: __func__\n    attributes:", "attribute set `get`: the C name `__func__` starts with `_`, and C keeps these names at file scope; choose another name" ; "a set enum that is a reserved word")]
#[test_case("operations:\n  list:", "operations:\n  enum-name: _Commands\n  list:", "the operations: the C name `_Commands` starts with `_`, and C keeps these names at file scope; choose another name" ; "a command enum with an underscore and a capital letter first")]
#[test_case("  - name: get\n    attributes:", "  - name: get\n    name-prefix: _get-\n    attributes:", "attribute `get.id`: the C name `_GET_ID` starts with `_`, and C keeps these names at file scope; choose another name" ; "a name prefix that starts the attribute names")]
#[test_case("name: tiny", "name: _tiny", "the family `_tiny`: the C name `_TINY_FAMILY_NAME` starts with `_`, and C keeps these names at file scope; choose another name" ; "a family that starts the family macros")]
#[test_case("  - name: get\n    attributes:", "  - name: get\n    doc: \"a\\x01b\"\n    attributes:", "attribute set `get`: a control character in a doc is not supported" ; "a set doc with a control character")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, doc: \"a\\0b\" }", "attribute `tiny.id`: a control character in a doc is not supported" ; "an attribute doc with a NUL")]
#[test_case("entries: [ read ]", "entries: [ read ], doc: \"a\\x7fb\"", "definition `perm`: a control character in a doc is not supported" ; "a definition doc with a delete character")]
#[test_case("entries: [ read ]", "entries: [ { name: read, doc: \"a\\x1bb\" } ]", "entry `perm.read`: a control character in a doc is not supported" ; "an entry doc with an escape character")]
#[test_case("{ name: get, doc: Get.,", "{ name: get, doc: \"G\\0et.\",", "operation `get`: a control character in a doc is not supported" ; "an operation doc with a NUL")]
fn a_spec_that_the_generator_refuses_names_the_place(from: &str, to: &str, message: &str) {
    assert_eq!(
        uapi(&TINY.replacen(from, to, 1)).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case("{ name: name, type: string }", "{ name: name, type: string, checks: { min: 1 } }", "attribute `tiny.name`: the check `min` does not apply to this attribute type" ; "a check of another type")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u8, checks: { max: 256 } }", "attribute `tiny.id`: max is 256, outside 0..=255" ; "a check outside the attribute type")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { min: -1 } }", "attribute `tiny.id`: min is -1, outside 0..=4294967295" ; "a negative check on an unsigned type")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { max: u64-max } }", "attribute `tiny.id`: max is 18446744073709551615, outside 0..=4294967295" ; "a limit wider than the attribute type")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { min: 10, max: 5 } }", "attribute `tiny.id`: min is 10, outside 0..=5" ; "a min above the max")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { max: u24-max } }", "attribute `tiny.id`: no integer constant `u24-max`" ; "a check that names no constant")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: indexed-array, sub-type: u32 }", "attribute `tiny.id`: this attribute type in a policy is not supported" ; "a type that a policy does not support")]
#[test_case("{ name: name, type: string }", "{ name: name, type: nest, nested-attributes: tiny }", "attribute set `tiny` nests itself" ; "a set that nests itself")]
#[test_case("{ name: name, type: string }", "{ name: name, type: nest, nested-attributes: get }", "the policy of attribute set `get` and the `do` request of operation `get` give the same C name `tiny_get_nl_policy`" ; "two policies with one name")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { flags-mask: get } }", "attribute `tiny.id`: no flags definition `get`" ; "a mask that names no flags")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { flags-mask: perm, max: 3 } }", "attribute `tiny.id`: `flags-mask` with `min` or `max` is not supported" ; "a mask with a bound")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: s32, checks: { flags-mask: perm } }", "attribute `tiny.id`: the check `flags-mask` does not apply to this attribute type" ; "a mask on a signed type")]
#[test_case("{ name: name, type: string }", "{ name: name, type: binary, checks: { exact-len: 4, min-len: 2 } }", "attribute `tiny.name`: `exact-len` with `min-len` or `max-len` is not supported" ; "an exact length with a bound")]
#[test_case("{ name: name, type: string }", "{ name: name, type: nest, checks: { max: 1 } }", "attribute `tiny.name`: the check `max` does not apply to this attribute type" ; "a check on a nest")]
#[test_case("{ name: id, type: u32 }", "{ name: id, type: u32, byte-order: little-endian }", "attribute `tiny.id`: this `byte-order` is not supported" ; "a little-endian integer")]
#[test_case("{ name: name, type: string }", "{ name: name, type: string, checks: { max-len: 40000 } }", "attribute `tiny.name`: max-len is 40000, outside 0..=32767" ; "a length out of range")]
#[test_case("attributes: [ id, name ]", "attributes: [ id, name, id ]", "operation `get`: the `do` request names the attribute `id` more than one time" ; "a request that names one attribute two times")]
fn a_request_that_the_policy_refuses_names_the_place(from: &str, to: &str, message: &str) {
    assert_eq!(
        generate(&TINY.replacen(from, to, 1), Output::Policy).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case("doc: A tiny family.", "doc: A tiny family.\nuapi-header: linux/a-b_c.h", Output::Policy, "#include <linux/a-b_c.h>" ; "a header name with each mark")]
#[test_case("MIT\n", "((GPL-2.0 WITH Linux-syscall-note) OR BSD-3-Clause)\n", Output::Uapi, "/* SPDX-License-Identifier: ((GPL-2.0 WITH Linux-syscall-note) OR BSD-3-Clause) */" ; "a license with each mark")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", r#"{ name: greeting, type: const, value: 'say "hi" \ ~' }"#, Output::Uapi, "#define TINY_GREETING\t\"say \\\"hi\\\" \\\\ ~\"" ; "a string constant with each printable mark")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", r#"{ name: greeting, type: const, value: '??/"' }"#, Output::Uapi, "#define TINY_GREETING\t\"\\?\\?/\\\"\"" ; "a trigraph before a quotation mark")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", r#"{ name: greeting, type: const, value: '?"??\?' }"#, Output::Uapi, "#define TINY_GREETING\t\"\\?\\\"\\?\\?\\\\\\?\"" ; "a question mark at each edge and next to each escape")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: flags, entries: [ max ] }", Output::Uapi, "\tTINY_PERM_MAX = 1," ; "an entry with the name of a max that is not written")]
#[test_case("{ name: perm, type: flags, entries: [ read ] }", "{ name: perm, type: enum, entries: [ { name: top, value: 2147483646 } ], render-max: true }", Output::Uapi, "\t__TINY_PERM_MAX," ; "the largest count")]
#[test_case("  - name: get\n    attributes:", "  - name: get\n    enum-name: interval\n    attributes:", Output::Uapi, "enum interval {" ; "an enum that starts with a keyword")]
#[test_case("  - name: get\n    attributes:", "  - name: get\n    enum-name: int-x\n    attributes:", Output::Uapi, "enum int_x {" ; "an enum that holds a keyword")]
#[test_case("operations:\n  list:", "operations:\n  enum-name: INT\n  list:", Output::Uapi, "enum INT {" ; "a keyword in upper case")]
#[test_case("{ name: name, type: string }", "{ name: name, type: pad }", Output::Policy, "\t[TINY_A_ID] = { .type = NLA_U32, }," ; "a request with a pad and another attribute")]
#[test_case("attributes: [ id, name ] } } }", "attributes: [ id, name ] }, reply: { attributes: [ id, id ] } } }", Output::Policy, "\t[TINY_A_ID] = { .type = NLA_U32, }," ; "a reply that names one attribute two times")]
fn a_value_at_the_edge_is_written_as_it_is(from: &str, to: &str, x: Output, line: &str) {
    assert_eq!(
        generate(&TINY.replacen(from, to, 1), x)
            .map(|x| x.lines().any(|l| l == line))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test]
fn a_doc_with_a_line_break_and_a_tab_is_written() {
    let x = Source::parse(
        "tiny.yaml",
        &TINY.replacen(
            "entries: [ read ]",
            "entries: [ read ], doc: \"Some\\n\\tflags.\"",
            1,
        ),
    )
    .and_then(|x| configure().kernel_doc(true).generate(&x, Output::Uapi));

    assert_eq!(
        x.map(|x| x.lines().any(|l| l == " * enum tiny_perm - Some flags."))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test]
fn two_range_records_with_one_name_are_refused() {
    let text = TINY
        .replacen("{ name: id, type: u32 }", "{ name: id, type: u32, checks: { min: 100000 } }", 1)
        .replacen("  - name: get\n    attributes:\n      - { name: id, type: u32 }\n", "  - { name: get, subset-of: tiny, attributes: [ { name: id, checks: { min: 200000 } } ] }\n", 1)
        + "    - { name: set, doc: Set., attribute-set: get, do: { request: { attributes: [ id ] } } }\n";

    assert_eq!(
        generate(&text, Output::Policy).map_err(|e| e.to_string()),
        Err(
            "attribute `tiny.id` and attribute `get.id` give the same C name `tiny_a_id_range`"
                .to_owned()
        )
    );
}

fn operations(count: u16) -> String {
    (2..=count).fold(TINY.to_owned(), |text, n| {
        format!("{text}    - {{ name: op{n}, doc: Op., attribute-set: tiny, do: {{ request: {{ attributes: [ id ] }} }} }}\n")
    })
}

#[test_case(Output::Uapi ; "in the uapi header")]
#[test_case(Output::Policy ; "in the policy header")]
#[test_case(Output::Family ; "in the family header")]
fn a_family_name_above_15_bytes_is_refused(x: Output) {
    assert_eq!(
        generate(&TINY.replacen("name: tiny", "name: tiny-family-name", 1), x)
            .map_err(|e| e.to_string()),
        Err(
            "the family `tiny-family-name`: the length of the name in bytes is 16, outside 0..=15"
                .to_owned()
        )
    );
}

#[test_case(Output::Uapi, "#define TINY_FAMILY_NAM_FAMILY_NAME\t\"tiny-family-nam\"" ; "in the uapi header")]
#[test_case(Output::Family, "\t.name = TINY_FAMILY_NAM_FAMILY_NAME," ; "in the family header")]
fn a_family_name_of_15_bytes_is_written(x: Output, line: &str) {
    assert_eq!(
        generate(&TINY.replacen("name: tiny", "name: tiny-family-nam", 1), x)
            .map(|x| x.lines().any(|l| l == line))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test_case(256, Output::Uapi, "operation `op256`: the command number is 256, outside 0..=255" ; "a command above one byte in the uapi header")]
#[test_case(256, Output::Policy, "operation `op256`: the command number is 256, outside 0..=255" ; "a command above one byte in the policy header")]
#[test_case(256, Output::Family, "operation `op256`: the command number is 256, outside 0..=255" ; "a command above one byte in the family header")]
#[test_case(255, Output::Family, "the count of the operations: `.resv_start_op` is 256, outside 0..=255" ; "a resv_start_op above one byte")]
fn a_command_that_does_not_fit_one_byte_is_refused(count: u16, x: Output, message: &str) {
    assert_eq!(
        generate(&operations(count), x).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case(255, Output::Uapi, "\tTINY_CMD_OP255," ; "the largest command in the uapi header")]
#[test_case(255, Output::Policy, "/* TINY_CMD_OP255 - do */" ; "the largest command in the policy header")]
#[test_case(254, Output::Family, "\t\t.cmd = TINY_CMD_OP254," ; "the largest command in the family header")]
fn the_largest_command_is_written(count: u16, x: Output, line: &str) {
    assert_eq!(
        generate(&operations(count), x)
            .map(|x| x.lines().any(|l| l == line))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test]
fn a_spec_path_with_a_line_break_is_refused() {
    let x = Source::parse("specs*\\\n/ int x; /*.yaml", TINY)
        .and_then(|x| configure().generate(&x, Output::Uapi));

    assert_eq!(
        x.map_err(|e| e.to_string()),
        Err(
            "specs*\\\n/ int x; /*.yaml: a control character in the path is not supported"
                .to_owned()
        )
    );
}

#[test]
fn a_spec_that_does_not_parse_is_a_spec_error() {
    assert!(matches!(
        uapi(&TINY.replace("name: tiny", "name: [tiny")),
        Err(Error::Spec(_))
    ));
}

#[test_case(TINY, "GPL-2.0", "the SPDX line of the spec is `MIT`, but `GPL-2.0` is required" ; "another license")]
#[test_case(&TINY.replacen("# SPDX-License-Identifier: MIT\n", "", 1), "MIT", "the spec has no SPDX line, but `MIT` is required" ; "no license")]
fn a_required_license_is_the_spdx_line_of_the_spec(text: &str, required: &str, message: &str) {
    let x = configure().license(required).generate(
        &Source::parse("tiny.yaml", text).expect("a valid spec"),
        Output::Uapi,
    );

    assert_eq!(x.map_err(|e| e.to_string()), Err(message.to_owned()));
}

#[test]
fn a_spec_that_cannot_be_read_names_its_path() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("none.yaml");

    assert!(
        matches!(Source::read(&path), Err(Error::Io { path: x, .. }) if x == path.display().to_string())
    );
}

const RELAY: &str = "name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }
    - { name: walk, doc: Walk., attribute-set: tiny, dont-validate: [ dump ], dump: { request: { attributes: [ id ] }, pre: walk_start } }
";

const PATH: &str = "but only a plain relative path of letters, digits and `. / _ -` is accepted";

#[test_case("attributes: [ id ] } } }", "attributes: [ id ] }, pre: get_pre } }", "operation `get`: `pre` or `post` on a `do` in the family header is not supported" ; "a pre on a do")]
#[test_case("attributes: [ id ] } } }", "attributes: [ id ] }, post: get_post } }", "operation `get`: `pre` or `post` on a `do` in the family header is not supported" ; "a post on a do")]
#[test_case("{ name: get, doc: Get.,", "{ name: get, doc: Get., config-cond: tiny,", "operation `get`: `config-cond` in the family header is not supported" ; "a config condition")]
#[test_case("{ name: get, doc: Get.,", "{ name: get, doc: Get., notify: walk,", "operation `get`: a notification in the family header is not supported" ; "a notify")]
#[test_case("{ name: get, doc: Get.,", "{ name: get, doc: Get., event: { attributes: [ id ] },", "operation `get`: a notification in the family header is not supported" ; "an event")]
#[test_case("{ name: walk, doc: Walk.,", "{ name: walk, doc: Walk., event: {},", "operation `walk`: a notification in the family header is not supported" ; "an event with a dump")]
#[test_case("{ name: get, doc: Get.,", "{ name: get, doc: Get., mcgrp: m,", "operation `get`: `mcgrp` in the family header is not supported" ; "a multicast group of an operation")]
#[test_case("operations:", "mcast-groups: { list: [ { name: m } ] }\noperations:", "the spec: `mcast-groups` in the family header is not supported" ; "multicast groups")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nkernel-family: { sock-priv: struct tiny_priv }", "the spec: `kernel-family.sock-priv` in the family header is not supported" ; "a socket private type")]
#[test_case("dont-validate: [ dump ], ", "", "operation `walk`: the `dump` has request attributes, but the table has no policy to check them; add `dump` to `dont-validate`" ; "a dump request with validation")]
#[test_case("dont-validate: [ dump ], ", "dont-validate: [ dump-strict ], ", "operation `walk`: the `dump` has request attributes, but the table has no policy to check them; add `dump` to `dont-validate`" ; "a dump request with only strict validation off")]
#[test_case("  list:\n    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }\n    - { name: walk", "  list:\n    - { name: walk-a, doc: A., do: {} }\n    - { name: walk_a, doc: B., do: {} }\n    - { name: walk", "operation `walk-a` and operation `walk_a` give the same C name `TINY_CMD_WALK_A`" ; "two operations with one C name")]
#[test_case("dump: { request: { attributes: [ id ] }", "dump: { request: { attributes: [ id, id ] }", "operation `walk`: the `dump` request names the attribute `id` more than one time" ; "a dump request that names one attribute two times")]
#[test_case("pre: walk_start", "pre: \"walk\\nstart\"", "the `dump.pre` of operation `walk`: `walk\nstart` cannot be part of a C identifier" ; "a hook with a line break")]
#[test_case("pre: walk_start", "post: \"walk*/start\"", "the `dump.post` of operation `walk`: `walk*/start` cannot be part of a C identifier" ; "a hook with the end mark of a comment")]
#[test_case("pre: walk_start", "pre: 'walk\"start'", "the `dump.pre` of operation `walk`: `walk\"start` cannot be part of a C identifier" ; "a hook with a quotation mark")]
#[test_case("pre: walk_start", "post: \"walk>start\"", "the `dump.post` of operation `walk`: `walk>start` cannot be part of a C identifier" ; "a hook with a greater-than mark")]
#[test_case("pre: walk_start", "pre: while", "the `dump.pre` of operation `walk`: the C name `while` is a keyword of C; choose another name" ; "a pre that is a keyword")]
#[test_case("pre: walk_start", "post: do", "the `dump.post` of operation `walk`: the C name `do` is a keyword of C; choose another name" ; "a post that is a keyword")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nkernel-family: { headers: [ \"x.h\\nint y;\" ] }", &format!("the spec: `kernel-family.headers` gives the header `x.h\nint y;`, {PATH}") ; "a header with a line break")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nkernel-family: { headers: [ \"x*/.h\" ] }", &format!("the spec: `kernel-family.headers` gives the header `x*/.h`, {PATH}") ; "a header with the end mark of a comment")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nkernel-family: { headers: [ 'x\".h' ] }", &format!("the spec: `kernel-family.headers` gives the header `x\".h`, {PATH}") ; "a header with a quotation mark")]
#[test_case("doc: A tiny family.", "doc: A tiny family.\nkernel-family: { headers: [ \"x>.h\" ] }", &format!("the spec: `kernel-family.headers` gives the header `x>.h`, {PATH}") ; "a header with a greater-than mark")]
#[test_case("    - { name: get, doc: Get., attribute-set: tiny, do: { request: { attributes: [ id ] } } }\n    - { name: walk, doc: Walk., attribute-set: tiny, dont-validate: [ dump ], dump: { request: { attributes: [ id ] }, pre: walk_start } }\n", "    - { name: get, doc: Get. }\n", "the operations: a family header with no `do` or `dump` is not supported" ; "no handler")]
#[test_case("pre: walk_start", "pre: __func__", "the `dump.pre` of operation `walk`: the C name `__func__` starts with `_`, and C keeps these names at file scope; choose another name" ; "a pre that is a reserved word")]
#[test_case("pre: walk_start", "post: _Walk_done", "the `dump.post` of operation `walk`: the C name `_Walk_done` starts with `_`, and C keeps these names at file scope; choose another name" ; "a post with an underscore and a capital letter first")]
#[test_case("name: tiny", "name: _tiny", "the `do` handler of operation `get`: the C name `_tiny_nl_get_doit` starts with `_`, and C keeps these names at file scope; choose another name" ; "a family that starts the handler names")]
#[test_case("pre: walk_start", "pre: _walk_start", "the `dump.pre` of operation `walk`: the C name `_walk_start` starts with `_`, and C keeps these names at file scope; choose another name" ; "a pre with an underscore and a small letter first")]
#[test_case("pre: walk_start", "pre: tiny_nl_ops", "the operation table and the `dump.pre` of operation `walk` give the same C name `tiny_nl_ops`" ; "a pre with the name of the table")]
#[test_case("pre: walk_start", "post: tiny_nl_family", "the family record and the `dump.post` of operation `walk` give the same C name `tiny_nl_family`" ; "a post with the name of the record")]
#[test_case("pre: walk_start", "pre: tiny_nl_get_doit", "the `do` handler of operation `get` and the `dump.pre` of operation `walk` give the same C name `tiny_nl_get_doit`" ; "a pre with the name of a handler")]
#[test_case("pre: walk_start", "post: tiny_walk_nl_policy", "the `dump` request of operation `walk` and the `dump.post` of operation `walk` give the same C name `tiny_walk_nl_policy`" ; "a post with the name of a policy")]
#[test_case("pre: walk_start", "pre: TINY_CMD_WALK", "operation `walk` and the `dump.pre` of operation `walk` give the same C name `TINY_CMD_WALK`" ; "a pre with the name of a command")]
#[test_case("pre: walk_start", "post: TINY_FAMILY_NAME", "the family `tiny` and the `dump.post` of operation `walk` give the same C name `TINY_FAMILY_NAME`" ; "a post with the name of a uapi macro")]
#[test_case("pre: walk_start", "pre: tiny-nl-ops", "the operation table and the `dump.pre` of operation `walk` give the same C name `tiny_nl_ops`" ; "a pre with dashes that clashes with the table after the mapping")]
#[test_case("pre: walk_start", "post: tiny-nl-get-doit", "the `do` handler of operation `get` and the `dump.post` of operation `walk` give the same C name `tiny_nl_get_doit`" ; "a post with dashes that clashes with a handler after the mapping")]
fn a_spec_that_the_family_header_refuses_names_the_place(from: &str, to: &str, message: &str) {
    assert_eq!(
        generate(&RELAY.replacen(from, to, 1), Output::Family).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_hook_with_the_name_of_a_command_is_refused_when_the_uapi_header_cannot_be_made() {
    let text = RELAY
        .replacen("doc: Walk.", "doc: \"Walk\\x01.\"", 1)
        .replacen("pre: walk_start", "pre: TINY_CMD_WALK", 1);

    assert_eq!(
        generate(&text, Output::Family).map_err(|e| e.to_string()),
        Err("operation `walk` and the `dump.pre` of operation `walk` give the same C name `TINY_CMD_WALK`".to_owned())
    );
}

#[test_case("post: TINY_FAMILY_NAME", "the family `tiny` and the `dump.post` of operation `walk` give the same C name `TINY_FAMILY_NAME`" ; "a post with the name of the family name macro")]
#[test_case("pre: TINY_FAMILY_VERSION", "the family `tiny` and the `dump.pre` of operation `walk` give the same C name `TINY_FAMILY_VERSION`" ; "a pre with the name of the family version macro")]
fn a_hook_with_the_name_of_a_family_macro_is_refused_when_the_uapi_header_cannot_be_made(
    hook: &str,
    message: &str,
) {
    let text = RELAY
        .replacen("doc: Walk.", "doc: \"Walk\\x01.\"", 1)
        .replacen("pre: walk_start", hook, 1);

    assert_eq!(
        generate(&text, Output::Family).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case(Output::Policy ; "the policy header")]
#[test_case(Output::Family ; "the family header")]
fn a_request_with_only_filler_attributes_is_refused(x: Output) {
    let text = RELAY.replacen(
        "attributes:\n      - { name: id, type: u32 }",
        "attributes:\n      - { name: id, type: u32 }\n      - { name: gap, type: pad }\n      - { name: old, type: unused }",
        1,
    );

    assert_eq!(
        generate(&text.replacen("attributes: [ id ]", "attributes: [ gap, old ]", 1), x)
            .map_err(|e| e.to_string()),
        Err("operation `get`: the `do` request has only `pad` and `unused` attributes, so its policy is empty; remove these attributes from the request".to_owned())
    );
}

fn nest(inner: &str) -> String {
    TINY.replacen(
        "{ name: name, type: string }",
        "{ name: name, type: nest, nested-attributes: inner }",
        1,
    )
    .replacen(
        "operations:",
        &format!("  - {{ name: inner, attributes: [ {inner} ] }}\noperations:"),
        1,
    )
}

fn fold(second: &str) -> String {
    TINY.replacen(
        "      - { name: name, type: string }\n",
        &format!(
            "      - {{ name: foo-bar, type: string }}\n      - {{ name: {second}, type: u32 }}\n"
        ),
        1,
    )
    .replacen(
        "attributes: [ id, name ]",
        &format!("attributes: [ foo-bar, {second} ]"),
        1,
    )
}

#[test_case(Output::Policy ; "the policy header")]
#[test_case(Output::Family ; "the family header")]
fn two_entries_of_one_policy_with_one_c_name_are_refused(x: Output) {
    assert_eq!(
        generate(&fold("foo_bar"), x).map_err(|e| e.to_string()),
        Err("attribute `tiny.foo-bar` and attribute `tiny.foo_bar` give the same C name `TINY_A_FOO_BAR`".to_owned())
    );
}

#[test]
fn two_entries_of_one_policy_with_two_c_names_are_written() {
    assert_eq!(
        generate(&fold("foo_baz"), Output::Policy)
            .map(|x| x
                .lines()
                .any(|l| l == "\t[TINY_A_FOO_BAZ] = { .type = NLA_U32, },"))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

const MAX: [(&str, &str); 2] = [
    (
        "{ name: name, type: string }",
        "{ name: max, type: string }",
    ),
    ("[ id, name ]", "[ id, max ]"),
];

const SHARED: [(&str, &str); 1] = [(
    "  - name: get\n    attributes:\n      - { name: id, type: u32 }",
    "  - name: get\n    name-prefix: tiny-a-\n    attributes:\n      - { name: key, type: u32 }",
)];

const COMMAND: [(&str, &str); 1] = [("{ name: get, doc: Get.,", "{ name: max, doc: Get.,")];

const MAXI: [(&str, &str); 2] = [
    (
        "{ name: name, type: string }",
        "{ name: maxi, type: string }",
    ),
    ("[ id, name ]", "[ id, maxi ]"),
];

fn edited(edits: &[(&str, &str)]) -> String {
    edits.iter().fold(TINY.to_owned(), |text, (from, to)| {
        text.replacen(from, to, 1)
    })
}

#[test_case(&MAX, Output::Policy, "attribute `tiny.max` and the max of attribute set `tiny` give the same C name `TINY_A_MAX`" ; "an attribute max in a request, the policy header")]
#[test_case(&MAX, Output::Family, "attribute `tiny.max` and the max of attribute set `tiny` give the same C name `TINY_A_MAX`" ; "an attribute max in a request, the family header")]
#[test_case(&COMMAND, Output::Policy, "operation `max` and the max of the operations give the same C name `TINY_CMD_MAX`" ; "an operation max, the policy header")]
#[test_case(&COMMAND, Output::Family, "operation `max` and the max of the operations give the same C name `TINY_CMD_MAX`" ; "an operation max, the family header")]
#[test_case(&SHARED, Output::Policy, "the count of attribute set `tiny` and the count of attribute set `get` give the same C name `__TINY_A_MAX`" ; "two sets with one prefix, the policy header")]
#[test_case(&SHARED, Output::Family, "the count of attribute set `tiny` and the count of attribute set `get` give the same C name `__TINY_A_MAX`" ; "two sets with one prefix, the family header")]
fn a_name_of_a_set_or_command_enum_that_another_member_has_is_refused(
    edits: &[(&str, &str)],
    x: Output,
    message: &str,
) {
    assert_eq!(
        generate(&edited(edits), x).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

const READER: [(&str, &str); 1] = [(
    "{ name: perm, type: flags, entries: [ read ] }",
    "{ name: nl-get-req, type: enum, entries: [ read ] }",
)];

#[test_case(Output::Policy ; "the policy header")]
#[test_case(Output::Family ; "the family header")]
fn a_definition_with_the_tag_of_a_request_reader_is_refused(x: Output) {
    assert_eq!(
        generate(&edited(&READER), x).map_err(|e| e.to_string()),
        Err("definition `nl-get-req` and the request reader of the `do` request of operation `get` give the same C name `tiny_nl_get_req`".to_owned())
    );
}

const REPLY_SET: [(&str, &str); 3] = [
    ("  - name: get\n", "  - name: get-req\n"),
    (
        "      - { name: name, type: string }\n",
        "      - { name: name, type: string }\n      - { name: inner, type: nest, nested-attributes: get-req }\n",
    ),
    (
        "attributes: [ id, name ] } } }",
        "attributes: [ id, name ] }, reply: { attributes: [ inner ] } } }",
    ),
];

#[test]
fn a_reply_record_with_the_tag_of_a_request_reader_is_refused() {
    assert_eq!(
        spec::generate(
            &configure().reply_header("tiny_nl_reply.h"),
            "tiny.yaml",
            &edited(&REPLY_SET),
            Output::Family,
        )
        .map_err(|e| e.to_string()),
        Err("attribute set `get-req` and the request reader of the `do` request of operation `get` give the same C name `tiny_nl_get_req`".to_owned())
    );
}

#[test_case(Output::Policy ; "the policy header")]
#[test_case(Output::Family ; "the family header")]
fn a_spec_whose_set_or_command_enums_cannot_be_made_is_refused(x: Output) {
    let text = edited(&MAX).replacen(
        "operations:\n  list:",
        "operations:\n  async-prefix: tiny-ntf-\n  list:",
        1,
    );

    assert_eq!(
        generate(&text, x).map_err(|e| e.to_string()),
        Err("the operations: a separate enum for notifications is not supported".to_owned())
    );
}

const UNDERSCORE: [(&str, &str); 4] = [
    ("name: tiny", "name: _tiny"),
    (
        "  - name: tiny\n",
        "  - name: tiny\n    name-prefix: tiny-a-\n",
    ),
    (
        "  - name: get\n",
        "  - name: get\n    name-prefix: tiny-get-\n",
    ),
    ("operations:\n", "operations:\n  name-prefix: tiny-cmd-\n"),
];

#[test]
fn a_family_that_starts_the_policy_names_is_refused() {
    assert_eq!(
        generate(&edited(&UNDERSCORE), Output::Policy).map_err(|e| e.to_string()),
        Err("the `do` request of operation `get`: the C name `_tiny_get_nl_policy` starts with `_`, and C keeps these names at file scope; choose another name".to_owned())
    );
}

#[test_case(Output::Policy, "\t[TINY_A_MAXI] = { .type = NLA_NUL_STRING, }," ; "the policy header")]
#[test_case(Output::Family, "\t[TINY_A_MAXI] = { .type = NLA_NUL_STRING, }," ; "the family header")]
fn an_attribute_maxi_is_written(x: Output, line: &str) {
    assert_eq!(
        generate(&edited(&MAXI), x)
            .map(|x| x.lines().any(|l| l == line))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

const FILLER: &str = "{ name: gap, type: pad }, { name: old, type: unused }";

fn empty(attribute: &str, set: &str) -> String {
    format!(
        "attribute `{attribute}` nests the attribute set `{set}`, but the set has no attribute other than `pad` and `unused`, so its policy is empty; give the set another attribute"
    )
}

#[test_case(Output::Policy ; "the policy header")]
#[test_case(Output::Family ; "the family header")]
fn a_nested_set_with_only_filler_attributes_is_refused(x: Output) {
    assert_eq!(
        generate(&nest(FILLER), x).map_err(|e| e.to_string()),
        Err(empty("tiny.name", "inner"))
    );
}

#[test]
fn a_set_with_only_filler_attributes_in_a_nest_of_a_nest_names_the_nearest_nest() {
    let text = nest("{ name: deep, type: nest, nested-attributes: bottom }").replacen(
        "operations:",
        &format!("  - {{ name: bottom, attributes: [ {FILLER} ] }}\noperations:"),
        1,
    );

    assert_eq!(
        generate(&text, Output::Policy).map_err(|e| e.to_string()),
        Err(empty("inner.deep", "bottom"))
    );
}

#[test]
fn a_nested_set_with_a_pad_and_another_attribute_is_written() {
    assert_eq!(
        generate(
            &nest("{ name: gap, type: pad }, { name: x, type: u32 }"),
            Output::Policy
        )
        .map(|x| x
            .lines()
            .any(|l| l == "\t[TINY_A_INNER_X] = { .type = NLA_U32, },"))
        .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test_case("pre: walk_start", "pre: while_start", "\t\t.start = while_start," ; "a hook that holds a keyword")]
#[test_case("pre: walk_start", "post: WHILE", "\t\t.done = WHILE," ; "a hook that is a keyword in upper case")]
#[test_case("pre: walk_start", "pre: walk_x_start", "\t\t.start = walk_x_start," ; "a hook with an underscore inside")]
#[test_case("pre: walk_start } }\n", "pre: walk_start } }\n    - { name: list, doc: List., dump: { pre: walk_start } }\n", "\t\t.start = walk_start," ; "a pre that two operations share")]
#[test_case("pre: walk_start", "pre: walk_start, post: walk_start", "\t\t.done = walk_start," ; "one function as the pre and the post")]
#[test_case("pre: walk_start", "post: walk__done", "\t\t.done = walk__done," ; "a hook that holds two underscores")]
#[test_case("pre: walk_start", "pre: walk-start", "\t\t.start = walk_start," ; "a pre with a dash")]
#[test_case("pre: walk_start", "post: walk-x-done", "\t\t.done = walk_x_done," ; "a post with two dashes")]
#[test_case("operations:\n  list:", "operations:\n  enum-name: walk-start\n  list:", "\t\t.start = walk_start," ; "a hook with the name of a uapi enum tag")]
#[test_case("pre: walk_start", "pre: tiny_cmd_walk", "\t\t.start = tiny_cmd_walk," ; "a hook that differs from a uapi name only in case")]
fn a_hook_at_the_edge_is_written_as_it_is(from: &str, to: &str, line: &str) {
    assert_eq!(
        generate(&RELAY.replacen(from, to, 1), Output::Family)
            .map(|x| x.lines().any(|l| l == line))
            .map_err(|e| e.to_string()),
        Ok(true)
    );
}

#[test_case("", Output::Family, "``" ; "an empty prefix")]
#[test_case("uapi>/", Output::Policy, "`uapi>/linux/tiny.h`" ; "a prefix with a greater-than mark")]
#[test_case("../", Output::Family, "`../linux/tiny.h`" ; "a prefix with a parent part")]
#[test_case("uapi//", Output::Policy, "`uapi//linux/tiny.h`" ; "a prefix with an empty part")]
#[test_case("uapi/\n", Output::Family, "`uapi/\nlinux/tiny.h`" ; "a prefix with a line break")]
fn a_kernel_include_prefix_that_is_no_plain_path_is_refused(prefix: &str, x: Output, header: &str) {
    let x = configure()
        .kernel_include_prefix(prefix)
        .generate(&Source::parse("tiny.yaml", RELAY).expect("a valid spec"), x);

    assert_eq!(
        x.map_err(|e| e.to_string()),
        Err(format!(
            "the `kernel_include_prefix` setting gives the header {header}, {PATH}"
        ))
    );
}

#[test_case(configure().validate_guard("HAVE-VALIDATE"), "the validate guard: `HAVE-VALIDATE` cannot be part of a C identifier" ; "a validate guard with a hyphen")]
#[test_case(configure().validate_guard("1HAVE"), "the validate guard: `1HAVE` cannot be part of a C identifier" ; "a validate guard with a digit first")]
#[test_case(configure().resv_start_op_guard("HAVE\n#define X"), "the resv_start_op guard: `HAVE\n#define X` cannot be part of a C identifier" ; "a resv_start_op guard with a line break")]
fn a_guard_that_is_no_c_identifier_is_refused(builder: netlinker_c::Builder, message: &str) {
    let x = spec::generate(&builder, "tiny.yaml", RELAY, Output::Family);

    assert_eq!(x.map_err(|e| e.to_string()), Err(message.to_owned()));
}

const REPLY: &str = "do: { request: { attributes: [ id, name ] } }";

fn user(edits: &[(&str, &str)]) -> Result<String, Error> {
    let text = edits.iter().fold(
        TINY.replacen(
            REPLY,
            "do: { request: { attributes: [ id ] }, reply: { attributes: [ id, name ] } }",
            1,
        ),
        |text, (from, to)| text.replacen(from, to, 1),
    );

    generate(&text, Output::User)
}

#[test_case(&[("{ name: name, type: string }", "{ name: int, type: string }"), ("id, name ]", "id, int ]")], "attribute `tiny.int`: the C name `int` is a keyword of C; choose another name" ; "a field that is a keyword")]
#[test_case(&[("{ name: name, type: string }", "{ name: present, type: string }"), ("id, name ]", "id, present ]")], "the presence bits of attribute set `tiny` and attribute `tiny.present` give the same C name `present`" ; "a field with the name of the presence bits")]
#[test_case(&[("{ name: name, type: string }", "{ name: a-b, type: string }\n      - { name: a_b, type: u8 }"), ("id, name ]", "id, a-b ]")], "attribute `tiny.a-b` and attribute `tiny.a_b` give the same C name `TINY_A_A_B`" ; "two fields with one C name")]
#[test_case(&[("{ name: name, type: string }", "{ name: name, type: flag, multi-attr: true }")], "attribute `tiny.name`: a `multi-attr` flag in the user header is not supported" ; "a flag with multi-attr")]
#[test_case(&[("{ name: name, type: string }", "{ name: name, type: binary, sub-type: u32 }")], "attribute `tiny.name`: `sub-type` in the user header is not supported" ; "a sub-type")]
#[test_case(&[("{ name: name, type: string }", "{ name: name, type: nest, nested-attributes: inner }"), ("  - name: get\n", "  - { name: inner, attributes: [ { name: gap, type: pad } ] }\n  - name: get\n")], "attribute set `inner` is part of a reply, but it has no attribute other than `pad` and `unused`, so its struct is empty; give the set another attribute" ; "a reply set with only filler")]
#[test_case(&[("{ name: name, type: string }", "{ name: name, type: nest }"), ("attributes: [ id ] }, reply", "attributes: [ id, name ] }, reply")], "attribute `tiny.name`: a nest with no `nested-attributes` in a request is not supported" ; "a request nest with no set")]
#[test_case(&[("{ name: name, type: string }", "{ name: name, type: nest, nested-attributes: get-do }"), ("attributes: [ id ] }, reply", "attributes: [ id, name ] }, reply"), ("  - name: get\n", "  - name: get-do\n")], "attribute set `get-do` and the `do` request of operation `get` give the same C name `tiny_nl_get_do_req`" ; "a request set and an operation request with one struct tag")]
#[test_case(&[("attribute-set: tiny, ", "attribute-set: tiny, mcgrp: m, ")], "operation `get`: `mcgrp` in the user header is not supported" ; "an operation with a multicast group")]
#[test_case(&[("attribute-set: tiny, ", "attribute-set: tiny, notify: get, ")], "operation `get`: `notify` in the user header is not supported" ; "a notification")]
#[test_case(&[("attribute-set: tiny, ", "attribute-set: tiny, event: { attributes: [ id ] }, ")], "operation `get`: `event` in the user header is not supported" ; "an event")]
#[test_case(&[("  list:\n", "  list:\n    - { name: walk, doc: Walk., event: {}, dump: {} }\n")], "operation `walk`: `event` in the user header is not supported" ; "an event with a dump")]
#[test_case(&[("  list:\n", "  list:\n    - { name: begin, doc: Begin., event: {}, mcgrp: m }\n")], "operation `begin`: `mcgrp` in the user header is not supported" ; "an event with a multicast group")]
#[test_case(&[("operations:", "mcast-groups: { list: [ { name: m } ] }\noperations:")], "the spec: `mcast-groups` in the user header is not supported" ; "multicast groups")]
fn a_spec_that_the_user_header_cannot_read_is_refused(edits: &[(&str, &str)], message: &str) {
    assert_eq!(
        user(edits).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_runtime_header_path_with_a_parent_part_is_refused() {
    let x = configure().runtime_header("../netlinker.h").generate(
        &Source::parse("tiny.yaml", TINY).expect("a valid spec"),
        Output::User,
    );

    assert_eq!(
        x.map_err(|e| e.to_string()),
        Err("the `runtime_header` setting gives the header `../netlinker.h`, but only a plain relative path of letters, digits and `. / _ -` is accepted".to_owned())
    );
}

fn split(text: &str) -> Result<String, Error> {
    configure()
        .split_ops(true)
        .generate(&Source::parse("tiny.yaml", text)?, Output::Family)
}

#[test_case("attributes: [ id ] } } }", "attributes: [ id ] }, pre: get_pre, post: get_post } }", ".pre_doit = get_pre," ; "hooks on a do")]
#[test_case("dont-validate: [ dump ], ", "", ".policy = tiny_walk_nl_policy," ; "a dump request with validation")]
fn the_split_table_takes_what_the_genl_ops_table_refuses(from: &str, to: &str, line: &str) {
    let text = split(&RELAY.replacen(from, to, 1)).expect("a family header");

    assert!(text.lines().any(|x| x.trim() == line), "{text}");
}

#[test_case("attributes: [ id ] } } }", "attributes: [ id ] }, pre: get_pre } }", "operation `get`: `pre` or `post` on a `do` in the family header is not supported" ; "hooks on a do")]
#[test_case("dont-validate: [ dump ], ", "", "operation `walk`: the `dump` has request attributes, but the table has no policy to check them; add `dump` to `dont-validate`" ; "a dump request with validation")]
fn the_guarded_split_table_refuses_what_its_genl_ops_table_refuses(
    from: &str,
    to: &str,
    message: &str,
) {
    let text = RELAY.replacen(from, to, 1);

    assert_eq!(
        configure()
            .split_ops_guard("HAVE_GENL_SPLIT_OPS")
            .generate(
                &Source::parse("tiny.yaml", &text).expect("a valid spec"),
                Output::Family,
            )
            .map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case("pre: get-pre", "the `do.pre` of operation `get`: the C name `while` is a keyword of C; choose another name" ; "a pre")]
#[test_case("post: get-post", "the `do.post` of operation `get`: the C name `while` is a keyword of C; choose another name" ; "a post")]
fn a_hook_of_a_do_names_its_place(hook: &str, message: &str) {
    let key = hook.split(':').next().unwrap_or_default();

    let text = RELAY.replacen(
        "attributes: [ id ] } } }",
        &format!("attributes: [ id ] }}, {key}: while }} }}"),
        1,
    );

    assert_eq!(
        split(&text).map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_hook_of_a_do_with_the_name_of_a_handler_is_refused() {
    let text = RELAY.replacen(
        "attributes: [ id ] } } }",
        "attributes: [ id ] }, pre: tiny_nl_get_doit } }",
        1,
    );

    assert_eq!(
        split(&text).map_err(|e| e.to_string()),
        Err("the `do` handler of operation `get` and the `do.pre` of operation `get` give the same C name `tiny_nl_get_doit`".to_owned())
    );
}

#[test]
fn a_split_table_of_more_than_255_entries_is_refused() {
    let ops: String = (0..128)
        .map(|n| format!("    - {{ name: op{n}, doc: X., do: {{}}, dump: {{}} }}\n"))
        .collect();

    let text =
        format!("name: tiny\ndoc: A tiny family.\nattribute-sets: []\noperations:\n  list:\n{ops}");

    let source = Source::parse("tiny.yaml", &text).expect("a valid spec");

    let tables = [configure(), configure().split_ops(true)].map(|x| {
        x.generate(&source, Output::Family)
            .map(|_| ())
            .map_err(|e| e.to_string())
    });

    assert_eq!(
        tables,
        [
            Ok(()),
            Err(
                "the count of the operation table: `.n_split_ops` is 256, outside 0..=255"
                    .to_owned()
            )
        ]
    );
}
