use crate::Error;
use netlinker_build::spec::{
    AttrSet, AttrType, Attribute, Definition, DefinitionType, EnumModel, Message, Operation,
    Operations, Protocol, Spec, Strict,
};
use std::collections::BTreeSet;

pub(crate) fn check(spec: &Spec) -> Result<(), Error> {
    if let Some(x) = spec.protocol {
        protocol(x)?;
    }

    let place = || "the spec".to_owned();

    absent(
        place,
        &[
            ("version", spec.version.is_some()),
            ("c-family-name", spec.c_family_name.is_some()),
            ("c-version-name", spec.c_version_name.is_some()),
            ("max-by-define", spec.max_by_define.is_some()),
            ("cmd-max-name", spec.cmd_max_name.is_some()),
            ("cmd-cnt-name", spec.cmd_cnt_name.is_some()),
            ("kernel-policy", spec.kernel_policy.is_some()),
        ],
    )?;

    ident(place, &spec.name)?;

    for x in spec.definitions.iter().flatten() {
        definition(x)?;
    }

    for x in &spec.attribute_sets {
        set(x)?;
    }

    let mut names = BTreeSet::new();

    if let Some(x) = spec
        .attribute_sets
        .iter()
        .find(|x| !names.insert(x.name.as_str()))
    {
        return Err(Error::SetName {
            name: x.name.clone(),
        });
    }

    operations(&spec.operations)?;

    for x in spec.mcast_groups.iter().flat_map(|x| &x.list) {
        absent(
            || format!("multicast group `{}`", x.name),
            &[("c-define-name", x.c_define_name.is_some())],
        )?;
    }

    Ok(())
}

const fn protocol(x: Protocol) -> Result<(), Error> {
    match x {
        Protocol::Genetlink => Ok(()),
        Protocol::GenetlinkC => Err(Error::Protocol {
            found: "genetlink-c",
        }),
        Protocol::GenetlinkLegacy => Err(Error::Protocol {
            found: "genetlink-legacy",
        }),
    }
}

fn absent(place: impl Fn() -> String, keys: &[(&'static str, bool)]) -> Result<(), Error> {
    match keys.iter().find(|(_, present)| *present) {
        Some((key, _)) => Err(Error::Key {
            place: place(),
            key,
        }),
        None => Ok(()),
    }
}

fn word(place: impl Fn() -> String, x: &str) -> Result<(), Error> {
    match !x.is_empty()
        && x.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        true => Ok(()),
        false => Err(Error::Name {
            place: place(),
            name: x.to_owned(),
        }),
    }
}

fn ident(place: impl Fn() -> String, x: &str) -> Result<(), Error> {
    word(&place, x)?;

    match x.starts_with(|c: char| c.is_ascii_digit()) {
        true => Err(Error::Name {
            place: place(),
            name: x.to_owned(),
        }),
        false => Ok(()),
    }
}

fn definition(x: &Definition) -> Result<(), Error> {
    let place = || format!("definition `{}`", x.name);

    absent(
        place,
        &[
            ("type: struct", x.r#type == DefinitionType::Struct),
            ("enum-name", x.enum_name.is_some()),
            ("name-prefix", x.name_prefix.is_some()),
            ("enum-cnt-name", x.enum_cnt_name.is_some()),
            ("members", x.members.is_some()),
        ],
    )?;

    word(place, &x.name)?;

    x.entries
        .iter()
        .flatten()
        .try_for_each(|entry| word(place, &entry.name))
}

fn set(x: &AttrSet<Strict>) -> Result<(), Error> {
    let place = || format!("attribute set `{}`", x.name);

    absent(
        place,
        &[
            ("attr-cnt-name", x.attr_cnt_name.is_some()),
            ("attr-max-name", x.attr_max_name.is_some()),
            ("header", x.header.is_some()),
            (
                "name-prefix in a subset",
                x.name_prefix.is_some() && x.subset_of.is_some(),
            ),
        ],
    )?;

    word(place, &x.name)?;

    if let Some(prefix) = &x.name_prefix {
        ident(place, prefix)?;
    }

    if let Some(Some(name)) = &x.enum_name {
        ident(place, name)?;
    }

    for a in &x.attributes {
        attribute(x, a)?;
    }

    match x.subset_of {
        Some(_) => Ok(()),
        None => numbered(
            place,
            &x.attributes,
            |a| &a.name,
            |a, expected| value(place, &a.name, a.value, expected),
        ),
    }
}

fn attribute(set: &AttrSet<Strict>, x: &Attribute<Strict>) -> Result<(), Error> {
    let place = || format!("attribute `{}.{}`", set.name, x.name);

    absent(
        place,
        &[
            ("type: bitfield32", x.r#type == Some(AttrType::Bitfield32)),
            ("struct", x.r#struct.is_some()),
            ("name-prefix", x.name_prefix.is_some()),
            (
                "checks: unterminated-ok",
                x.checks
                    .as_ref()
                    .is_some_and(|x| x.unterminated_ok.is_some()),
            ),
        ],
    )?;

    word(place, &x.name)?;

    match (x.r#type, &set.subset_of) {
        (None, None) => Err(Error::NoType { place: place() }),
        _ => Ok(()),
    }
}

fn operations(x: &Operations<Strict>) -> Result<(), Error> {
    let place = || "operations".to_owned();

    absent(
        place,
        &[
            (
                "enum-model: directional",
                x.enum_model == Some(EnumModel::Directional),
            ),
            ("fixed-header", x.fixed_header.is_some()),
        ],
    )?;

    if let Some(prefix) = &x.name_prefix {
        ident(place, prefix)?;
    }

    if let Some(Some(name)) = &x.enum_name {
        ident(place, name)?;
    }

    numbered(
        place,
        &x.list,
        |op| &op.name,
        |op, expected| {
            operation(op)?;

            value(place, &op.name, op.value, expected)
        },
    )
}

fn numbered<T>(
    place: impl Fn() -> String,
    list: &[T],
    name: impl Fn(&T) -> &str,
    mut each: impl FnMut(&T, u16) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut next = Some(1);

    for x in list {
        let expected = next.ok_or_else(|| Error::TooMany {
            place: place(),
            name: name(x).to_owned(),
            max: u16::MAX,
        })?;

        each(x, expected)?;

        next = expected.checked_add(1);
    }

    Ok(())
}

fn operation(x: &Operation<Strict>) -> Result<(), Error> {
    let place = || format!("operation `{}`", x.name);

    let numbered = [&x.r#do, &x.dump]
        .into_iter()
        .flatten()
        .flat_map(|x| [&x.request, &x.reply])
        .flatten()
        .any(|x: &Message| x.value.is_some());

    absent(
        place,
        &[
            ("fixed-header", x.fixed_header.is_some()),
            ("value of a request or a reply", numbered),
        ],
    )?;

    word(place, &x.name)
}

fn value(
    place: impl Fn() -> String,
    name: &str,
    value: Option<u16>,
    expected: u16,
) -> Result<(), Error> {
    match value {
        Some(value) if value != expected => Err(Error::Value {
            place: place(),
            name: name.to_owned(),
            value,
            expected,
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use crate::plain::check;
    use netlinker_build::spec::{Operation, Spec, Strict};

    const TINY: &str = "name: tiny
doc: A tiny family.
attribute-sets:
  - name: tiny
    attributes:
      - { name: a1, type: u32 }
operations:
  list:
    - { name: o1, doc: D. }
";

    fn tiny() -> Spec {
        TINY.parse().expect("a valid spec")
    }

    fn operation(spec: &Spec, name: String, value: Option<u16>) -> Operation<Strict> {
        let mut x = spec.operations.list.first().expect("one operation").clone();

        x.name = name;
        x.value = value;

        x
    }

    fn operations(count: u32, last: Operation<Strict>) -> Spec {
        let mut spec = tiny();

        let list: Vec<_> = (2..count)
            .map(|n| operation(&spec, format!("o{n}"), None))
            .chain([last])
            .collect();

        spec.operations.list.extend(list);

        spec
    }

    #[test]
    fn an_operation_after_the_largest_value_is_refused_before_its_name_is_checked() {
        let last = operation(&tiny(), "x\n*/ int y; /*".to_owned(), Some(1));

        assert_eq!(
            check(&operations(65_536, last)).map_err(|e| e.to_string()),
            Err("operations: `x\n*/ int y; /*` comes after the largest value, 65535".to_owned())
        );
    }

    #[test]
    fn an_operation_at_the_largest_value_passes() {
        let last = operation(&tiny(), "last".to_owned(), Some(u16::MAX));

        assert_eq!(
            check(&operations(65_535, last)).map_err(|e| e.to_string()),
            Ok(())
        );
    }

    #[test]
    fn an_attribute_after_the_largest_value_is_refused() {
        let mut spec = tiny();

        let attributes = spec
            .attribute_sets
            .first_mut()
            .map(|x| &mut x.attributes)
            .expect("one attribute set");

        let first = attributes.first().expect("one attribute").clone();

        attributes.extend((2..=65_536).map(|n| {
            let mut x = first.clone();

            x.name = format!("a{n}");

            x
        }));

        assert_eq!(
            check(&spec).map_err(|e| e.to_string()),
            Err("attribute set `tiny`: `a65536` comes after the largest value, 65535".to_owned())
        );
    }
}
