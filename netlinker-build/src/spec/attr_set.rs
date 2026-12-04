use crate::spec::{ByteOrder, DisplayHint, Extension, Literal, extension::extensible};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AttrType {
    Unused,
    Pad,
    Flag,
    Binary,
    Bitfield32,
    Uint,
    Sint,
    U8,
    U16,
    U32,
    U64,
    S8,
    S16,
    S32,
    S64,
    String,
    Nest,
    IndexedArray,
    NestTypeValue,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Checks {
    pub flags_mask: Option<String>,
    pub min: Option<Literal>,
    pub max: Option<Literal>,
    pub min_len: Option<Literal>,
    pub max_len: Option<Literal>,
    pub exact_len: Option<Literal>,
    pub unterminated_ok: Option<bool>,
}

extensible! {
    pub struct Attribute<X: Extension>(X::Attribute) {
        required name: String = "name",
        optional r#type: AttrType = "type",
        optional doc: String = "doc",
        optional value: u16 = "value",
        optional type_value: Vec<String> = "type-value",
        optional byte_order: ByteOrder = "byte-order",
        optional multi_attr: bool = "multi-attr",
        optional nested_attributes: String = "nested-attributes",
        optional r#enum: String = "enum",
        optional enum_as_flags: bool = "enum-as-flags",
        optional checks: Checks = "checks",
        optional sub_type: AttrType = "sub-type",
        optional display_hint: DisplayHint = "display-hint",
        optional name_prefix: String = "name-prefix",
        optional r#struct: String = "struct",
    }
}

extensible! {
    pub struct AttrSet<X: Extension>(X::AttrSet) {
        required name: String = "name",
        required attributes: Vec<Attribute<X>> = "attributes",
        optional name_prefix: String = "name-prefix",
        optional enum_name: Option<String> = "enum-name",
        optional doc: String = "doc",
        optional subset_of: String = "subset-of",
        optional attr_cnt_name: String = "attr-cnt-name",
        optional attr_max_name: String = "attr-max-name",
        optional header: String = "header",
    }
}
