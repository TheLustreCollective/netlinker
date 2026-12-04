use netlinker_build::{configure, spec::Spec};
use proptest::{collection::vec, prelude::*, sample::Index};

const TYPES: [&str; 14] = [
    "u8", "u16", "u32", "u64", "s8", "s16", "s32", "s64", "uint", "sint", "flag", "string",
    "binary", "nest",
];

const RESERVED: [&str; 6] = ["attr", "payload", "self", "super", "crate", "new"];

const SUFFIXES: [&str; 3] = ["-do", "-dump", "-set"];

#[derive(Clone, Debug)]
struct Attribute {
    r#type: Index,
    multi: bool,
    big: bool,
    colour: bool,
    nest: Index,
}

fn words(n: usize) -> impl Strategy<Value = Vec<String>> {
    prop::collection::btree_set("[a-z](-?[a-z]){1,6}", n).prop_map(|xs| {
        xs.into_iter()
            .filter(|x| !RESERVED.contains(&x.as_str()))
            .filter(|x| !SUFFIXES.iter().any(|s| x.ends_with(s)))
            .collect()
    })
}

fn attribute() -> impl Strategy<Value = Attribute> {
    (
        any::<Index>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<Index>(),
    )
        .prop_map(|(r#type, multi, big, colour, nest)| Attribute {
            r#type,
            multi,
            big,
            colour,
            nest,
        })
}

fn yaml_attribute(name: &str, x: &Attribute, later: &[String]) -> String {
    let kind = match *x.r#type.get(&TYPES) {
        "nest" if later.is_empty() => "u32",
        other => other,
    };

    let mut line = format!("      - {{ name: {name}, type: {kind}");

    if kind == "nest" {
        line += &format!(", nested-attributes: {}", x.nest.get(later));
    }

    if x.multi && kind != "flag" {
        line += ", multi-attr: true";
    }

    if x.big && ["u16", "u32", "u64", "s16", "s32", "s64"].contains(&kind) {
        line += ", byte-order: big-endian";
    }

    if x.colour && ["u8", "u16", "u32"].contains(&kind) {
        line += ", enum: colour";
    }

    line + " }\n"
}

fn spec() -> impl Strategy<Value = String> {
    (
        words(4),
        vec(vec(attribute(), 1..6), 1..4),
        vec((any::<Index>(), any::<Index>(), any::<bool>()), 1..4),
    )
        .prop_filter("names for each set and operation", |(names, sets, ops)| {
            names.len() >= sets.len().max(ops.len())
        })
        .prop_flat_map(|(names, sets, ops)| {
            let attrs: usize = sets.iter().map(Vec::len).sum();

            (Just(names), Just(sets), Just(ops), words(attrs), vec(any::<bool>(), 64))
        })
        .prop_filter("a name for each attribute", |(_, sets, _, attrs, _)| {
            attrs.len() >= sets.iter().map(Vec::len).sum()
        })
        .prop_map(|(names, sets, ops, attrs, picks)| {
            let set_names: Vec<String> = names.iter().map(|x| format!("{x}-set")).collect();
            let mut attr_names = attrs.into_iter();

            let mut text = String::from(
                "name: arbitrary\ndoc: An arbitrary family.\ndefinitions:\n  - name: colour\n    type: enum\n    entries: [red, green, blue]\nattribute-sets:\n",
            );

            let mut members: Vec<(&str, Vec<String>)> = vec![];

            for (i, (set_name, set)) in set_names.iter().zip(&sets).enumerate() {
                let later = set_names.get(i + 1..sets.len()).unwrap_or_default();
                let names: Vec<String> = set.iter().filter_map(|_| attr_names.next()).collect();

                text += &format!("  - name: {set_name}\n    attributes:\n");

                for (name, x) in names.iter().zip(set) {
                    text += &yaml_attribute(name, x, later);
                }

                members.push((set_name, names));
            }

            text += "operations:\n  list:\n";

            for ((set, cut, dump), name) in ops.iter().zip(&names) {
                let (set_name, all) = set.get(&members);

                let pick = |offset: usize| -> Vec<&str> {
                    all.iter()
                        .zip(picks.iter().cycle().skip(offset))
                        .filter(|(_, keep)| **keep)
                        .map(|(x, _)| x.as_str())
                        .collect()
                };

                let reply = |xs: Vec<&str>| format!("{{ reply: {{ attributes: [{}] }} }}", xs.join(", "));
                let offset = cut.index(8);

                text += &format!(
                    "    - name: {name}\n      doc: An operation.\n      attribute-set: {set_name}\n      do: {}\n",
                    reply(pick(offset))
                );

                if *dump {
                    text += &format!("      dump: {}\n", reply(pick(offset + 1)));
                }
            }

            text
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn the_output_for_an_arbitrary_small_spec_parses_as_rust(text in spec()) {
        let spec: Spec = text.parse().unwrap();
        let out = configure().generate(&spec);

        prop_assert!(
            matches!(out.as_deref().map(syn::parse_file), Ok(Ok(_))),
            "{text}\n{out:?}"
        );
    }
}
