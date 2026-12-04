mod attr_set;
mod definition;
pub(crate) mod extension;

pub use crate::spec::{
    attr_set::{AttrSet, AttrType, Attribute, Checks},
    definition::{
        ByteOrder, Definition, DefinitionType, DisplayHint, Entry, Literal, Member, MemberType,
        Scope,
    },
    extension::{Extension, NoProperties, Strict},
};
use crate::{
    Error,
    spec::{definition::present, extension::extensible},
};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Protocol {
    Genetlink,
    GenetlinkC,
    GenetlinkLegacy,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum KernelPolicy {
    Split,
    PerOp,
    Global,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum EnumModel {
    Unified,
    Directional,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OpFlag {
    AdminPerm,
    UnsAdminPerm,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DontValidate {
    Strict,
    Dump,
    DumpStrict,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub attributes: Option<Vec<String>>,
    pub value: Option<u16>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SubOperation {
    pub request: Option<Message>,
    pub reply: Option<Message>,
    pub pre: Option<String>,
    pub post: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub attributes: Option<Vec<String>>,
}

extensible! {
    pub struct Operation<X: Extension>(X::Operation) {
        required name: String = "name",
        required doc: String = "doc",
        optional value: u16 = "value",
        optional attribute_set: String = "attribute-set",
        optional flags: Vec<OpFlag> = "flags",
        optional dont_validate: Vec<DontValidate> = "dont-validate",
        optional config_cond: String = "config-cond",
        optional fixed_header: String = "fixed-header",
        optional r#do: SubOperation = "do",
        optional dump: SubOperation = "dump",
        optional notify: String = "notify",
        optional event: Event = "event",
        optional mcgrp: String = "mcgrp",
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case", bound = "")]
pub struct Operations<X: Extension> {
    pub list: Vec<Operation<X>>,
    pub enum_model: Option<EnumModel>,
    pub name_prefix: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub enum_name: Option<Option<String>>,
    pub async_prefix: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub async_enum: Option<Option<String>>,
    pub fixed_header: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct McastGroup {
    pub name: String,
    pub c_define_name: Option<String>,
    pub flags: Option<Vec<OpFlag>>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct McastGroups {
    pub list: Vec<McastGroup>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct KernelFamily {
    pub headers: Option<Vec<String>>,
    pub sock_priv: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case", bound = "")]
pub struct Spec<X: Extension = Strict> {
    pub name: String,
    pub doc: String,
    pub attribute_sets: Vec<AttrSet<X>>,
    pub operations: Operations<X>,
    pub protocol: Option<Protocol>,
    pub uapi_header: Option<String>,
    pub c_family_name: Option<String>,
    pub c_version_name: Option<String>,
    pub max_by_define: Option<bool>,
    pub cmd_max_name: Option<String>,
    pub cmd_cnt_name: Option<String>,
    pub kernel_policy: Option<KernelPolicy>,
    pub version: Option<u8>,
    pub definitions: Option<Vec<Definition>>,
    pub mcast_groups: Option<McastGroups>,
    pub kernel_family: Option<KernelFamily>,
}

impl<X: Extension> core::str::FromStr for Spec<X> {
    type Err = Error;

    fn from_str(x: &str) -> Result<Self, Error> {
        serde_saphyr::from_str(x).map_err(|e| Error::Parse {
            message: e.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Error,
        spec::{AttrType, Definition, Entry, Literal, Spec},
    };
    use insta::assert_snapshot;
    use test_case::test_case;

    const SPEC: &str = r#"
name: sample
doc: A sample family.
protocol: genetlink-legacy
version: 2
definitions:
  - name: mode
    type: enum
    value-start: 1
    enum-name:
    entries: [ idle, { name: busy, doc: Busy. }, { name: gone, value: 9 }, last ]
attribute-sets:
  - name: device
    name-prefix: sample-device-
    attr-cnt-name: __sample-device-max
    attributes:
      - name: id
        type: u32
        checks:
          max: 100
          unterminated-ok: true
      - name: mode
        type: u8
        enum: mode
operations:
  enum-name: sample-cmd
  list:
    - name: get
      doc: Get one device.
      attribute-set: device
      flags: [ admin-perm ]
      dump:
        request:
          attributes: [ id ]
        reply:
          attributes: [ id, mode ]
"#;

    fn spec(x: &str) -> Spec {
        x.parse().unwrap()
    }

    #[test]
    fn a_spec_keeps_the_properties_that_the_rust_output_does_not_use() {
        let x = spec(SPEC);

        let [set] = x.attribute_sets.as_slice() else {
            panic!("one set");
        };

        let [id, _] = set.attributes.as_slice() else {
            panic!("two attributes");
        };

        let checks = id.checks.as_ref().unwrap();

        assert_eq!(
            (
                set.name_prefix.as_deref(),
                set.attr_cnt_name.as_deref(),
                id.r#type,
                &checks.max,
                checks.unterminated_ok,
                &x.operations.enum_name,
                x.version,
            ),
            (
                Some("sample-device-"),
                Some("__sample-device-max"),
                Some(AttrType::U32),
                &Some(Literal::Int(100)),
                Some(true),
                &Some(Some("sample-cmd".to_owned())),
                Some(2),
            )
        );
    }

    #[test]
    fn a_null_enum_name_differs_from_an_absent_one() {
        let x = spec(SPEC);

        let [mode] = x.definitions.as_deref().unwrap() else {
            panic!("one definition");
        };

        assert_eq!(
            (
                &mode.enum_name,
                &x.attribute_sets.first().unwrap().enum_name
            ),
            (&Some(None), &None)
        );
    }

    #[test]
    fn an_entry_is_a_name_or_a_mapping_and_counts_from_value_start() {
        let x = spec(SPEC);

        let mode = x.definitions.as_deref().unwrap().first().unwrap();

        let values = mode
            .values()
            .unwrap()
            .map(|x| x.map(|(x, value)| (x.name.as_str(), value)))
            .collect::<Result<Vec<_>, Error>>()
            .unwrap();

        assert_eq!(
            (values, mode.entries.as_deref().unwrap().get(1)),
            (
                vec![("idle", 1), ("busy", 2), ("gone", 9), ("last", 10)],
                Some(&Entry {
                    name: "busy".to_owned(),
                    value: None,
                    doc: Some("Busy.".to_owned()),
                })
            )
        );
    }

    #[test_case("entries: [{ name: a, value: 9223372036854775807 }, b]", "definition `hue`: entry `b` has no value and comes after the largest value, 9223372036854775807" ; "an entry after the largest integer")]
    #[test_case("entries: [{ name: a, value: 9223372036854775807 }, { name: b, value: 7 }, c]", "[9223372036854775807, 7, 8]" ; "an explicit value after the largest integer")]
    #[test_case("entries: [a, { name: b, value: 9223372036854775807 }]", "[0, 9223372036854775807]" ; "the last entry at the largest integer")]
    #[test_case("value-start: 9223372036854775807, entries: [a]", "[9223372036854775807]" ; "one entry from the largest integer")]
    #[test_case("value-start: 9223372036854775807, entries: [a, b]", "definition `hue`: entry `b` has no value and comes after the largest value, 9223372036854775807" ; "two entries from the largest integer")]
    fn only_an_entry_that_needs_a_value_past_the_largest_integer_is_an_error(
        body: &str,
        outcome: &str,
    ) {
        let x: Definition =
            serde_saphyr::from_str(&format!("{{ name: hue, type: enum, {body} }}")).unwrap();

        let values = x
            .values()
            .unwrap()
            .map(|x| x.map(|(_, value)| value))
            .collect::<Result<Vec<_>, Error>>();

        assert_eq!(
            values.map_or_else(|e| e.to_string(), |x| format!("{x:?}")),
            outcome
        );
    }

    #[test]
    fn an_unknown_property_is_an_error_with_its_place() {
        let x = SPEC.replace(
            "        enum: mode\n",
            "        enum: mode\n        key: devices\n",
        );

        assert_snapshot!(x.parse::<Spec>().unwrap_err(), @"
        error: line 25 column 9: invalid value: property `key`, expected no extra property in this place
          --> <input>:25:9
           |
        23 |         type: u8
        24 |         enum: mode
        25 |         key: devices
           |         ^ invalid value: property `key`, expected no extra property in this place
        26 | operations:
        27 |   enum-name: sample-cmd
           |
        ");
    }

    #[test]
    fn an_unknown_property_of_an_operation_is_an_error_with_its_place() {
        let x = SPEC.replace("      flags:", "      colour: red\n      flags:");

        assert_snapshot!(x.parse::<Spec>().unwrap_err(), @"
        error: line 31 column 7: invalid value: property `colour`, expected no extra property in this place
          --> <input>:31:7
           |
        29 |       doc: Get one device.
        30 |       attribute-set: device
        31 |       colour: red
           |       ^ invalid value: property `colour`, expected no extra property in this place
        32 |       flags: [ admin-perm ]
        33 |       dump:
           |
        ");
    }

    #[test]
    fn an_unknown_top_level_property_is_an_error_with_its_place() {
        let x = SPEC.replace("version: 2", "version: 2\nflavour: plain");

        assert_snapshot!(x.parse::<Spec>().unwrap_err(), @"
        error: line 6 column 1: unknown field `flavour`, expected one of name, doc, attribute-sets, operations, protocol, uapi-header, c-family-name, c-version-name, max-by-define, cmd-max-name, cmd-cnt-name, kernel-policy, version, definitions, mcast-groups, kernel-family
         --> <input>:6:1
          |
        4 | protocol: genetlink-legacy
        5 | version: 2
        6 | flavour: plain
          | ^ unknown field `flavour`, expected one of name, doc, attribute-sets, operations, protocol, uapi-header, c-family-name, c-version-name, max-by-define, cmd-max-name, cmd-cnt-name, kernel-policy, version, definitions, mcast-groups, kernel-family
        7 | definitions:
        8 |   - name: mode
          |
        ");
    }
}
