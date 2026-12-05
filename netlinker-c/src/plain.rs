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
        None => (1..=u16::MAX)
            .zip(&x.attributes)
            .try_for_each(|(expected, a)| value(place, &a.name, a.value, expected)),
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

    for (expected, op) in (1..=u16::MAX).zip(&x.list) {
        operation(op)?;

        value(place, &op.name, op.value, expected)?;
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
