mod spec;

use insta::assert_snapshot;
use netlinker_c::{Builder, Output, configure};
use test_case::test_case;

const STOCK: &str = include_str!("reply/stock.yaml");
const LISTS: &str = include_str!("reply/lists.yaml");
const VALUES: &str = include_str!("reply/values.yaml");

fn lists(builder: &Builder) -> String {
    spec::generate(builder, "tests/reply/lists.yaml", LISTS, Output::Reply).expect("a header")
}

fn values(builder: &Builder) -> String {
    spec::generate(builder, "tests/reply/values.yaml", VALUES, Output::Reply).expect("a header")
}

fn stock() -> Builder {
    [
        "optionals.weight",
        "optionals.note",
        "optionals.extra",
        "optionals.parent",
        "owner.alias",
        "route.wire",
        "route.hops",
    ]
    .into_iter()
    .fold(configure(), Builder::optional)
    .one_of("route")
    .reply_header("stock_nl_reply.h")
}

#[test]
fn the_reply_header_of_the_stock_spec() {
    assert_snapshot!(
        spec::generate(&stock(), "tests/reply/stock.yaml", STOCK, Output::Reply).expect("a header")
    );
}

#[test]
fn the_family_header_with_a_reply_header() {
    assert_snapshot!(
        spec::generate(&stock(), "tests/reply/stock.yaml", STOCK, Output::Family)
            .expect("a header")
    );
}

#[test]
fn a_pushed_scalar_list() {
    assert_snapshot!(lists(&configure().push("walk.tag")));
}

#[test]
fn a_pushed_string_list() {
    assert_snapshot!(lists(&configure().push("walk.label")));
}

#[test]
fn a_pushed_nest_list() {
    assert_snapshot!(lists(&configure().push("walk.owner")));
}

#[test]
fn a_pushed_list_in_the_item_of_a_pulled_nest_list() {
    assert_snapshot!(lists(&configure().push("shelf.slot")));
}

#[test]
fn a_pulled_list_in_the_item_of_a_pushed_nest_list() {
    assert_snapshot!(lists(&configure().push("item.shelf")));
}

#[test]
fn a_values_list_of_scalars_and_strings() {
    assert_snapshot!(values(&configure().push_values("walk.counter")));
}

#[test]
fn a_values_list_with_optional_attributes() {
    assert_snapshot!(values(
        &configure()
            .push_values("walk.counter")
            .optional("counter.unit")
            .optional("counter.name")
    ));
}

#[test]
fn a_values_list_with_a_binary_attribute() {
    assert_snapshot!(values(&configure().push_values("walk.chunk")));
}

#[test]
fn a_set_that_is_only_the_item_of_a_values_list_has_no_record() {
    let text = VALUES.replace("[ counter, chunk, shelf, tag ]", "[ counter, tag ]");

    assert_snapshot!(
        spec::generate(
            &configure().push_values("walk.counter"),
            "tests/reply/values.yaml",
            &text,
            Output::Reply,
        )
        .expect("a header")
    );
}

#[test]
fn a_binary_attribute_only_in_a_values_only_set_has_no_binary_struct() {
    let text = VALUES.replace("[ counter, chunk, shelf, tag ]", "[ chunk, tag ]");

    assert_snapshot!(
        spec::generate(
            &configure().push_values("walk.chunk"),
            "tests/reply/values.yaml",
            &text,
            Output::Reply,
        )
        .expect("a header")
    );
}

#[test]
fn a_set_that_is_the_item_of_a_values_list_and_a_single_nest_has_a_record() {
    let text = VALUES
        .replace(
            "      - { name: tag, type: u32, multi-attr: true }\n",
            "      - { name: tag, type: u32, multi-attr: true }\n      - { name: top, type: nest, nested-attributes: counter }\n",
        )
        .replace("[ counter, chunk, shelf, tag ]", "[ counter, top ]");

    assert_snapshot!(
        spec::generate(
            &configure().push_values("walk.counter"),
            "tests/reply/values.yaml",
            &text,
            Output::Reply,
        )
        .expect("a header")
    );
}

#[test]
fn a_values_list_in_the_item_of_a_pulled_nest_list() {
    assert_snapshot!(values(&configure().push_values("shelf.counter")));
}

fn partial(text: &str, x: Output) -> String {
    spec::generate(
        &configure()
            .partial("walk.shelf")
            .reply_header("lists_nl_reply.h"),
        "tests/reply/lists.yaml",
        text,
        x,
    )
    .expect("a header")
}

fn done() -> String {
    LISTS.replace(
        "      dump:\n",
        "      do:\n        reply:\n          attributes: [ tag, label, owner, shelf ]\n      dump:\n",
    )
}

#[test]
fn the_reply_header_of_a_partial_list() {
    assert_snapshot!(partial(&done(), Output::Reply));
}

#[test]
fn the_reply_header_of_a_partial_list_that_only_the_dump_reply_puts() {
    assert_snapshot!(partial(LISTS, Output::Reply));
}

#[test]
fn the_family_header_of_a_partial_list() {
    assert_snapshot!(partial(&done(), Output::Family));
}

#[test_case(configure().partial("item.shelf"), LISTS, &[], "setting `item.shelf`: no operation `item`" ; "a path of a set")]
#[test_case(configure().partial("walk"), LISTS, &[], "setting `walk`: this setting needs a `<set|op>.<attribute>` path" ; "a path with no attribute")]
#[test_case(configure().partial("walk.nope"), LISTS, &[], "setting `walk.nope`: no attribute `nope`" ; "a path that names no attribute")]
#[test_case(configure().partial("walk.shelf"), LISTS, &[("dump:", "do:")], "setting `walk.shelf`: partial needs an operation with a dump reply" ; "an operation with no dump reply")]
#[test_case(configure().partial("walk.shelf"), LISTS, &[("owner, shelf ]", "owner ]")], "setting `walk.shelf`: partial needs an attribute of the dump reply" ; "an attribute that is not in the dump reply")]
#[test_case(configure().partial("walk.shelf"), LISTS, &[("nested-attributes: shelf, multi-attr: true", "nested-attributes: shelf")], "setting `walk.shelf`: partial needs a `multi-attr` attribute" ; "an attribute that is not a list")]
#[test_case(configure().partial("walk.owner"), LISTS, &[], "setting `walk.owner`: partial needs the last attribute of the dump reply" ; "a list that is not the last attribute")]
#[test_case(configure().partial("walk.owner").partial("walk.shelf"), LISTS, &[], "setting `walk.owner`: partial needs the last attribute of the dump reply" ; "two lists of one operation")]
#[test_case(configure().push("walk.shelf").partial("walk.shelf"), LISTS, &[], "setting `walk.shelf`: partial needs a pulled list, but push or push-values names the list" ; "a pushed list")]
#[test_case(configure().push("item.shelf").partial("walk.shelf"), LISTS, &[], "setting `walk.shelf`: partial needs a pulled list, but push or push-values names the list" ; "a list that push names by its set")]
#[test_case(configure().push_values("walk.counter").partial("walk.counter"), VALUES, &[("[ counter, chunk, shelf, tag ]", "[ tag, counter ]")], "setting `walk.counter`: partial needs a pulled list, but push or push-values names the list" ; "a list put by value")]
fn a_partial_list_that_cannot_be_made_names_the_path(
    builder: Builder,
    text: &str,
    edits: &[(&str, &str)],
    message: &str,
) {
    let text = edits
        .iter()
        .fold(text.to_owned(), |text, (from, to)| text.replace(from, to));

    assert_eq!(
        spec::generate(&builder, "tests/reply/lists.yaml", &text, Output::Reply)
            .map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_push_path_given_twice_is_a_push_path_given_once() {
    assert_eq!(
        lists(&configure().push("walk.tag").push("walk.tag")),
        lists(&configure().push("walk.tag"))
    );
}

#[test]
fn a_reply_header_path_that_adds_a_line_of_c_is_refused() {
    let x = spec::generate(
        &configure().reply_header("x.h>\nint x;"),
        "tests/reply/stock.yaml",
        STOCK,
        Output::Family,
    )
    .map_err(|e| e.to_string());

    assert_eq!(
        x,
        Err("the `reply_header` setting gives the header `x.h>\nint x;`, but only a plain relative path of letters, digits and `. / _ -` is accepted".to_owned())
    );
}

const TINY: &str = "# SPDX-License-Identifier: MIT
name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: id, type: u32 }
      - { name: name, type: string }
      - { name: live, type: flag }
      - { name: size, type: u64 }
      - { name: owner, type: nest, nested-attributes: owner }
  - name: owner
    attributes:
      - { name: uid, type: u32 }
      - { name: gid, type: u32 }
operations:
  list:
    - { name: get, doc: Get., attribute-set: tiny, do: { reply: { attributes: [ id, name, owner ] } } }
";

const REPLY: &str = "do: { reply: { attributes: [ id, name, owner ] } }";
const TAG: (&str, &str) = (
    "      - { name: size, type: u64 }\n",
    "      - { name: size, type: u64 }\n      - { name: tag, type: u32, multi-attr: true }\n",
);
const LIST: &str = "id, name, owner ]";

#[test_case(configure().one_of("owner"), &[], "attribute `owner.uid`: one_of on an attribute that is not optional is not supported" ; "one_of on a set with a required attribute")]
#[test_case(configure().optional("get.live"), &[], "setting `get.live`: optional needs an attribute that is not a flag or multi-attr" ; "optional on a flag")]
#[test_case(configure().optional_reply("owner.uid"), &[], "setting `owner.uid`: a one-side optional needs an `<op>.<attribute>` path: the record of a set is one type for requests and replies" ; "a one-side optional on a set")]
#[test_case(configure().optional("a.b.c"), &[], "setting `a.b.c`: a path is `<set|op>` or `<set|op>.<attribute>`" ; "a path of three parts")]
#[test_case(configure().optional("nope.id"), &[], "setting `nope.id`: no attribute set or operation `nope`" ; "an owner that does not exist")]
#[test_case(configure().push("nope.id"), &[], "setting `nope.id`: no attribute set or operation `nope`" ; "a pushed list of an owner that does not exist")]
#[test_case(configure().push_values("nope.id"), &[], "setting `nope.id`: no attribute set or operation `nope`" ; "a values list of an owner that does not exist")]
#[test_case(configure().optional("get.nope"), &[], "setting `get.nope`: no attribute `nope`" ; "an attribute that does not exist")]
#[test_case(configure().optional("get"), &[], "setting `get`: this setting needs a `<set|op>.<attribute>` path" ; "optional with no attribute")]
#[test_case(configure().one_of("owner.uid"), &[], "setting `owner.uid`: this setting needs the path of an attribute set" ; "one_of on an attribute")]
#[test_case(configure().one_of("nope"), &[], "setting `nope`: no attribute set `nope`" ; "one_of on a set that does not exist")]
#[test_case(configure(), &[(LIST, "id, size ]")], "attribute `tiny.size`: a 64-bit attribute in a reply needs a `pad` attribute in its set, for `nla_put_u64_64bit`" ; "a 64-bit attribute with no pad")]
#[test_case(configure(), &[(REPLY, "notify: get")], "operation `get`: `notify` in the reply header is not supported" ; "a notify operation")]
#[test_case(configure(), &[(REPLY, "do: { request: { attributes: [ id ] } }")], "the operations: a reply header with no reply attributes is not supported" ; "a family with no reply")]
#[test_case(configure(), &[(LIST, "live ]"), ("type: flag", "type: flag, multi-attr: true")], "attribute `tiny.live`: a `multi-attr` flag in the reply header is not supported" ; "a multi-attr flag")]
#[test_case(configure(), &[("type: nest, nested-attributes: owner", "type: nest")], "attribute `tiny.owner`: a nest with no `nested-attributes` in the reply header is not supported" ; "a nest with no set")]
#[test_case(configure(), &[(LIST, "live ]"), ("type: flag", "type: pad")], "attribute set `tiny` is part of a reply, but it has no attribute other than `pad` and `unused`, so its struct is empty; give the set another attribute" ; "a reply of a pad")]
#[test_case(configure(), &[("name: owner\n", "name: get-attrs\n"), ("nested-attributes: owner", "nested-attributes: get-attrs")], "attribute set `get-attrs` and operation `get` give the same C name `tiny_nl_get_attrs`" ; "a set record with the name of a reply record")]
#[test_case(configure().optional("get.id").optional("get.present"), &[(LIST, "id, present ]"), ("name: name, type: string", "name: present, type: u32")], "the presence bits of attribute set `tiny` and attribute `tiny.present` give the same C name `present`" ; "an attribute named present")]
#[test_case(configure().optional("owner.uid").optional("owner.kind").one_of("owner"), &[("name: gid", "name: kind")], "the variant kind of attribute set `owner` and attribute `owner.kind` give the same C name `kind`" ; "an attribute named kind in a one_of set")]
#[test_case(configure().push("get.nope"), &[], "setting `get.nope`: no attribute `nope`" ; "a push path that names no attribute")]
#[test_case(configure().push("get"), &[], "setting `get`: this setting needs a `<set|op>.<attribute>` path" ; "a push path with no attribute")]
#[test_case(configure().push("get.id"), &[], "setting `get.id`: push needs a `multi-attr` attribute of a reply" ; "a push of an attribute that is not multi-attr")]
#[test_case(configure().push("get.tag"), &[TAG], "setting `get.tag`: push needs a `multi-attr` attribute of a reply" ; "a push of an operation attribute that is not in the reply")]
#[test_case(configure().push("tiny.tag"), &[TAG], "setting `tiny.tag`: push needs a `multi-attr` attribute of a reply" ; "a push of a set attribute that is not in a reply")]
fn a_reply_header_that_cannot_be_made_names_the_place(
    builder: Builder,
    edits: &[(&str, &str)],
    message: &str,
) {
    let text = edits
        .iter()
        .fold(TINY.to_owned(), |text, (from, to)| text.replace(from, to));

    assert_eq!(
        spec::generate(&builder, "tests/reply/stock.yaml", &text, Output::Reply)
            .map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test_case(configure().push_values("walk.nope"), VALUES, &[], "setting `walk.nope`: no attribute `nope`" ; "a path that names no attribute")]
#[test_case(configure().push_values("walk"), VALUES, &[], "setting `walk`: this setting needs a `<set|op>.<attribute>` path" ; "a path with no attribute")]
#[test_case(configure().push_values("counter.unit"), VALUES, &[], "setting `counter.unit`: push-values needs a `multi-attr` nest attribute of a reply" ; "an attribute that is not a list")]
#[test_case(configure().push_values("walk.tag"), VALUES, &[], "setting `walk.tag`: push-values needs a list of nests; a list of scalars or strings is a pulled or a pushed list" ; "a list of scalars")]
#[test_case(configure().push_values("walk.shelf"), VALUES, &[], "setting `walk.shelf`: attribute `shelf.spot` is a nest, but push-values needs flat items" ; "an item with a nest")]
#[test_case(configure().push_values("walk.shelf"), VALUES, &[("      - { name: spot, type: nest, nested-attributes: chunk }\n", "")], "setting `walk.shelf`: attribute `shelf.counter` is a list, but push-values needs flat items" ; "an item with a list")]
#[test_case(configure().optional("chunk.id").optional("chunk.data").one_of("chunk").push_values("walk.chunk"), VALUES, &[], "setting `walk.chunk`: the item set `chunk` is a one_of set, but push-values needs flat items" ; "an item of a one_of set")]
#[test_case(configure().push("walk.counter").push_values("walk.counter"), VALUES, &[], "setting `walk.counter`: the list is in push and in push-values" ; "a list in push")]
#[test_case(configure().push("item.counter").push_values("walk.counter"), VALUES, &[], "setting `walk.counter`: the list is in push and in push-values" ; "a list of an operation that push names by its set")]
#[test_case(configure().push_values("walk.counter"), VALUES, &[("name: unit", "name: type")], "the values functions of attribute set `counter` and attribute `counter.type` give the same C name `type`" ; "an item attribute with the name of a parameter")]
fn a_values_list_that_cannot_be_made_names_the_path(
    builder: Builder,
    text: &str,
    edits: &[(&str, &str)],
    message: &str,
) {
    let text = edits
        .iter()
        .fold(text.to_owned(), |text, (from, to)| text.replace(from, to));

    assert_eq!(
        spec::generate(&builder, "tests/reply/values.yaml", &text, Output::Reply)
            .map_err(|e| e.to_string()),
        Err(message.to_owned())
    );
}

#[test]
fn a_values_list_and_a_pushed_list_of_two_operations_with_one_set_are_made() {
    let text = VALUES.replace(
        "operations:\n  list:\n",
        "operations:\n  list:\n    - { name: scan, doc: Scan., attribute-set: item, dump: { reply: { attributes: [ counter ] } } }\n",
    );

    assert!(
        spec::generate(
            &configure().push("scan.counter").push_values("walk.counter"),
            "tests/reply/values.yaml",
            &text,
            Output::Reply,
        )
        .is_ok()
    );
}
