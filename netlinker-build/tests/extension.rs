use insta::assert_snapshot;
use netlinker_build::spec::{Extension, NoProperties, Spec};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq)]
struct Keys;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SetKeys {
    key_rule: Option<Rule>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Rule {
    SnakeCase,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct AttrKey {
    key: Option<String>,
}

impl Extension for Keys {
    type AttrSet = SetKeys;
    type Attribute = AttrKey;
    type Operation = NoProperties;
}

const SPEC: &str = r#"
name: sample
doc: A sample family.
attribute-sets:
  - name: device
    key-rule: snake-case
    attributes:
      - name: hdr
        type: string
        key: devices
      - name: index
        type: u16
operations:
  list: []
"#;

#[test]
fn an_extension_types_the_properties_that_it_adds() {
    let x: Spec<Keys> = SPEC.parse().unwrap();

    let set = x.attribute_sets.first().unwrap();

    assert_eq!(
        (
            &set.ext.key_rule,
            set.attributes
                .iter()
                .map(|x| x.ext.key.as_deref())
                .collect::<Vec<_>>()
        ),
        (&Some(Rule::SnakeCase), vec![Some("devices"), None])
    );
}

#[test]
fn without_the_extension_the_first_added_property_is_an_error() {
    assert_snapshot!(SPEC.parse::<Spec>().unwrap_err(), @"
    error: line 6 column 5: invalid value: property `key-rule`, expected no extra property in this place
     --> <input>:6:5
      |
    4 | attribute-sets:
    5 |   - name: device
    6 |     key-rule: snake-case
      |     ^ invalid value: property `key-rule`, expected no extra property in this place
    7 |     attributes:
    8 |       - name: hdr
      |
    ");
}

#[test]
fn an_extension_refuses_a_property_that_it_does_not_know() {
    let x = SPEC.replace(
        "        key: devices",
        "        key: devices\n        key-format: [ mapping ]",
    );

    assert_snapshot!(x.parse::<Spec<Keys>>().unwrap_err(), @"
    error: line 11 column 9: unknown field `key-format`, expected one of key
      --> <input>:11:9
       |
     9 |         type: string
    10 |         key: devices
    11 |         key-format: [ mapping ]
       |         ^ unknown field `key-format`, expected one of key
    12 |       - name: index
    13 |         type: u16
       |
    ");
}

#[test]
fn an_extension_property_of_the_wrong_type_is_an_error_with_its_place() {
    let x = SPEC.replace("key-rule: snake-case", "key-rule: camel-case");

    assert_snapshot!(x.parse::<Spec<Keys>>().unwrap_err(), @"
    error: line 6 column 15: unknown variant `camel-case`, expected one of snake-case
     --> <input>:6:15
      |
    4 | attribute-sets:
    5 |   - name: device
    6 |     key-rule: camel-case
      |               ^ unknown variant `camel-case`, expected one of snake-case
    7 |     attributes:
    8 |       - name: hdr
      |
    ");
}
