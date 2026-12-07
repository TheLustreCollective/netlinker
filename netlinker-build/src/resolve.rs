use crate::{
    Error,
    spec::{
        AttrSet, AttrType, Attribute, Definition, EnumModel, Extension, Message, Operation, Spec,
    },
};
use ordermap::{OrderMap, ordermap, orderset};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Resolved<'s, X: Extension> {
    pub spec: &'s Spec<X>,
    sets: OrderMap<&'s str, Set<'s, X>>,
    operations: OrderMap<&'s str, Op<'s, X>>,
    definitions: OrderMap<&'s str, &'s Definition>,
}

#[derive(Debug)]
pub struct Set<'s, X: Extension> {
    pub spec: &'s AttrSet<X>,
    attributes: OrderMap<&'s str, Attr<'s, X>>,
}

#[derive(Debug)]
pub struct Attr<'s, X: Extension> {
    pub value: u16,
    pub spec: &'s Attribute<X>,
    pub base: &'s Attribute<X>,
}

#[derive(Debug)]
pub struct Op<'s, X: Extension> {
    pub spec: &'s Operation<X>,
    pub request: Option<u16>,
    pub reply: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Call,
    Event,
    Notification,
}

impl<X: Extension> Op<'_, X> {
    pub const fn kind(&self) -> Kind {
        let request = self.spec.r#do.is_some() || self.spec.dump.is_some();

        match (&self.spec.notify, request, &self.spec.event) {
            (Some(_), _, _) => Kind::Notification,
            (None, true, _) | (None, false, None) => Kind::Call,
            (None, false, Some(_)) => Kind::Event,
        }
    }
}

fn reference(place: String, kind: &'static str, name: &str) -> Error {
    Error::Reference {
        place,
        kind,
        name: name.to_owned(),
    }
}

const LARGEST_ATTRIBUTE_BELOW_THE_FLAG_BITS: u16 = 0x3fff;

struct Item<'a> {
    place: String,
    kind: &'static str,
    name: &'a str,
}

impl Item<'_> {
    fn after(self, limit: u16) -> Error {
        Error::Overflow {
            place: self.place,
            item: self.kind,
            name: self.name.to_owned(),
            limit: i64::from(limit),
        }
    }

    fn above(self, value: u16, limit: u16) -> Error {
        Error::TooLarge {
            place: self.place,
            item: self.kind,
            name: self.name.to_owned(),
            value,
            limit,
        }
    }

    fn repeated(self) -> Error {
        Error::Repeated {
            place: self.place,
            kind: self.kind,
            name: self.name.to_owned(),
        }
    }
}

fn insert_new<'s, V>(
    map: &mut OrderMap<&'s str, V>,
    name: &'s str,
    value: V,
    item: impl FnOnce() -> Item<'s>,
) -> Result<(), Error> {
    match map.insert(name, value) {
        None => Ok(()),
        Some(_) => Err(item().repeated()),
    }
}

fn distinct<'s>(
    place: impl Fn() -> String,
    kind: &'static str,
    names: impl IntoIterator<Item = &'s str>,
) -> Result<(), Error> {
    let mut seen = orderset! {};

    names
        .into_iter()
        .try_for_each(|name| match seen.insert(name) {
            true => Ok(()),
            false => Err(Item {
                place: place(),
                kind,
                name,
            }
            .repeated()),
        })
}

struct Count {
    next: Option<u16>,
    limit: u16,
}

impl Count {
    const fn start(limit: u16) -> Self {
        Self {
            next: Some(1),
            limit,
        }
    }

    fn number<'a>(
        &mut self,
        own: Option<u16>,
        item: impl FnOnce() -> Item<'a>,
    ) -> Result<u16, Error> {
        let value = match own {
            Some(x) if x > self.limit => Err(item().above(x, self.limit)),
            Some(x) => Ok(x),
            None => self.next.ok_or_else(|| item().after(self.limit)),
        }?;

        self.next = value.checked_add(1).filter(|x| *x <= self.limit);

        Ok(value)
    }
}

impl<'s, X: Extension> Attr<'s, X> {
    pub fn property<T: ?Sized>(
        &self,
        f: impl Fn(&'s Attribute<X>) -> Option<&'s T>,
    ) -> Option<&'s T> {
        f(self.spec).or_else(|| f(self.base))
    }
}

impl<'s, X: Extension> Set<'s, X> {
    pub fn attributes(&self) -> impl Iterator<Item = &Attr<'s, X>> {
        self.attributes.values()
    }

    pub fn attribute(&self, name: &str) -> Option<&Attr<'s, X>> {
        self.attributes.get(name)
    }

    fn numbered(spec: &'s AttrSet<X>) -> Result<Self, Error> {
        let mut count = Count::start(LARGEST_ATTRIBUTE_BELOW_THE_FLAG_BITS);

        let mut taken = BTreeMap::new();

        let place = || format!("attribute set `{}`", spec.name);

        let attributes = spec.attributes.iter().try_fold(ordermap! {}, |mut xs, x| {
            let item = || Item {
                place: place(),
                kind: "attribute",
                name: &x.name,
            };

            let value = count.number(x.value, item)?;

            // Only unused and pad attributes have 0, and the codec reads none of them.
            if value != 0
                && let Some(first) = taken.insert(value, x.name.as_str())
            {
                return Err(Error::SameNumber {
                    place: place(),
                    first: first.to_owned(),
                    second: x.name.clone(),
                    value,
                });
            }

            insert_new(
                &mut xs,
                &x.name,
                Attr {
                    value,
                    spec: x,
                    base: x,
                },
                item,
            )?;

            Ok(xs)
        })?;

        Ok(Self { spec, attributes })
    }

    fn subset(spec: &'s AttrSet<X>, base: &Self) -> Result<Self, Error> {
        let place = || format!("attribute set `{}`", spec.name);

        let attributes = spec.attributes.iter().try_fold(ordermap! {}, |mut xs, x| {
            let real = base
                .attributes
                .get(x.name.as_str())
                .ok_or_else(|| reference(place(), "attribute", &x.name))?;

            if let Some(value) = x.value
                && value != real.value
            {
                return Err(Error::Renumbered {
                    place: place(),
                    name: x.name.clone(),
                    value,
                    base: real.value,
                });
            }

            insert_new(
                &mut xs,
                &x.name,
                Attr {
                    value: real.value,
                    spec: x,
                    base: real.base,
                },
                || Item {
                    place: place(),
                    kind: "attribute",
                    name: &x.name,
                },
            )?;

            Ok(xs)
        })?;

        Ok(Self { spec, attributes })
    }
}

impl<'s, X: Extension> Resolved<'s, X> {
    pub fn new(spec: &'s Spec<X>) -> Result<Self, Error> {
        let definitions = definitions(spec)?;

        distinct(
            || "multicast groups".to_owned(),
            "multicast group",
            spec.mcast_groups
                .iter()
                .flat_map(|x| &x.list)
                .map(|x| x.name.as_str()),
        )?;

        let mut sets = ordermap! {};

        let set = |x: &'s AttrSet<X>| {
            move || Item {
                place: "attribute sets".to_owned(),
                kind: "attribute set",
                name: &x.name,
            }
        };

        for x in spec.attribute_sets.iter().filter(|x| x.subset_of.is_none()) {
            insert_new(&mut sets, &x.name, Set::numbered(x)?, set(x))?;
        }

        for x in &spec.attribute_sets {
            if let Some(base) = &x.subset_of {
                let base = sets.get(base.as_str()).ok_or_else(|| {
                    reference(format!("attribute set `{}`", x.name), "attribute set", base)
                })?;

                let subset = Set::subset(x, base)?;

                insert_new(&mut sets, &x.name, subset, set(x))?;
            }
        }

        let x = Self {
            spec,
            operations: operations(spec)?,
            sets,
            definitions,
        };

        x.check()?;

        Ok(x)
    }

    pub fn set(&self, name: &str) -> Option<&Set<'s, X>> {
        self.sets.get(name)
    }

    pub fn sets(&self) -> impl Iterator<Item = &Set<'s, X>> {
        self.sets.values()
    }

    pub fn operation(&self, name: &str) -> Option<&Op<'s, X>> {
        self.operations.get(name)
    }

    pub fn operations(&self) -> impl Iterator<Item = &Op<'s, X>> {
        self.operations.values()
    }

    pub fn definition(&self, name: &str) -> Option<&'s Definition> {
        self.definitions.get(name).copied()
    }

    fn check(&self) -> Result<(), Error> {
        for set in self.sets.values() {
            for x in set.attributes.values() {
                self.check_attribute(set, x)?;
            }
        }

        for op in self.operations.values() {
            self.check_operation(op.spec)?;
        }

        Ok(())
    }

    fn check_attribute(&self, set: &Set<'s, X>, x: &Attr<'s, X>) -> Result<(), Error> {
        let place = || format!("attribute `{}.{}`", set.spec.name, x.spec.name);

        if x.value == 0
            && !matches!(
                x.property(|x| x.r#type.as_ref()),
                Some(AttrType::Unused | AttrType::Pad)
            )
        {
            return Err(Error::Reserved { place: place() });
        }

        if let Some(name) = x.property(|x| x.nested_attributes.as_ref())
            && !self.sets.contains_key(name.as_str())
        {
            return Err(reference(place(), "attribute set", name));
        }

        if let Some(name) = x.property(|x| x.r#enum.as_ref())
            && !self.definitions.contains_key(name.as_str())
        {
            return Err(reference(place(), "definition", name));
        }

        Ok(())
    }

    fn check_operation(&self, op: &Operation<X>) -> Result<(), Error> {
        let place = format!("operation `{}`", op.name);

        let messages = [&op.r#do, &op.dump]
            .into_iter()
            .flatten()
            .flat_map(|x| [&x.request, &x.reply])
            .flatten()
            .filter_map(|x: &Message| x.attributes.as_ref());

        let events = op.event.iter().filter_map(|x| x.attributes.as_ref());

        let names: Vec<&String> = messages.chain(events).flatten().collect();

        let Some(set) = &op.attribute_set else {
            return match names.first() {
                Some(name) => Err(reference(place, "attribute set for attribute", name)),
                None => Ok(()),
            };
        };

        let set = self
            .sets
            .get(set.as_str())
            .ok_or_else(|| reference(place.clone(), "attribute set", set))?;

        match names
            .into_iter()
            .find(|x| !set.attributes.contains_key(x.as_str()))
        {
            Some(name) => Err(reference(place, "attribute", name)),
            None => Ok(()),
        }
    }
}

fn definitions<X: Extension>(spec: &Spec<X>) -> Result<OrderMap<&str, &Definition>, Error> {
    spec.definitions
        .iter()
        .flatten()
        .try_fold(ordermap! {}, |mut xs, x| {
            let place = || format!("definition `{}`", x.name);

            distinct(
                place,
                "entry",
                x.entries.iter().flatten().map(|x| x.name.as_str()),
            )?;

            distinct(
                place,
                "member",
                x.members.iter().flatten().map(|x| x.name.as_str()),
            )?;

            insert_new(&mut xs, &x.name, x, || Item {
                place: "definitions".to_owned(),
                kind: "definition",
                name: &x.name,
            })?;

            Ok(xs)
        })
}

fn operations<X: Extension>(spec: &Spec<X>) -> Result<OrderMap<&str, Op<'_, X>>, Error> {
    let list = &spec.operations.list;

    match spec.operations.enum_model {
        None | Some(EnumModel::Unified) => unified(list),
        Some(EnumModel::Directional) => directional(list),
    }
}

fn unified<X: Extension>(list: &[Operation<X>]) -> Result<OrderMap<&str, Op<'_, X>>, Error> {
    let mut count = Count::start(u16::MAX);

    list.iter().try_fold(ordermap! {}, |mut xs, x| {
        let item = || Item {
            place: "operations".to_owned(),
            kind: "operation",
            name: &x.name,
        };

        let value = count.number(x.value, item)?;

        insert_new(
            &mut xs,
            &x.name,
            Op {
                spec: x,
                request: Some(value),
                reply: Some(value),
            },
            item,
        )?;

        Ok(xs)
    })
}

fn directional<X: Extension>(list: &[Operation<X>]) -> Result<OrderMap<&str, Op<'_, X>>, Error> {
    let (mut request, mut reply) = (Count::start(u16::MAX), Count::start(u16::MAX));

    let mut xs = ordermap! {};

    for x in list {
        let side = |kind| Item {
            place: "operations".to_owned(),
            kind,
            name: &x.name,
        };

        let op = match (&x.r#do, &x.dump) {
            _ if x.notify.is_some() || x.event.is_some() => Op {
                spec: x,
                request: None,
                reply: Some(reply.number(x.value, || side("reply of operation"))?),
            },
            (Some(mode), _) | (None, Some(mode)) => {
                let given = |x: &Message| x.value.filter(|x| *x != 0);

                let request = request.number(mode.request.as_ref().and_then(given), || {
                    side("request of operation")
                })?;

                let reply = mode
                    .reply
                    .as_ref()
                    .map(|x| reply.number(given(x), || side("reply of operation")))
                    .transpose()?;

                Op {
                    spec: x,
                    request: Some(request),
                    reply,
                }
            }
            (None, None) => {
                return Err(Error::Unnumbered {
                    place: format!("operation `{}`", x.name),
                });
            }
        };

        insert_new(&mut xs, &x.name, op, || side("operation"))?;
    }

    Ok(xs)
}

#[cfg(test)]
mod tests {
    use crate::{
        Error,
        resolve::{Kind, Op, Resolved},
        spec::{Spec, Strict},
    };
    use test_case::test_case;

    const SETS: &str = r#"
name: sample
doc: A sample family.
attribute-sets:
  - name: health
    attributes:
      - { name: unspec, type: unused, value: 0 }
      - { name: pad, type: pad, value: 0 }
      - { name: hdr, type: unused }
      - { name: healthy, type: u8 }
      - { name: far, type: u32, value: 10 }
      - { name: next, type: u32 }
  - name: some
    subset-of: health
    attributes:
      - { name: next }
      - { name: healthy, doc: Only here. }
operations:
  list:
    - { name: a, doc: A., attribute-set: health, do: { reply: { attributes: [ healthy ] } } }
    - { name: b, doc: B., value: 7 }
    - { name: c, doc: C. }
"#;

    fn spec(x: &str) -> Spec {
        x.parse().unwrap()
    }

    fn values(spec: &Spec, set: &str) -> Vec<(String, u16)> {
        Resolved::new(spec)
            .unwrap()
            .set(set)
            .unwrap()
            .attributes()
            .map(|x| (x.spec.name.clone(), x.value))
            .collect()
    }

    fn owned(xs: &[(&str, u16)]) -> Vec<(String, u16)> {
        xs.iter().map(|(x, v)| ((*x).to_owned(), *v)).collect()
    }

    #[test]
    fn an_explicit_value_restarts_the_count() {
        assert_eq!(
            values(&spec(SETS), "health"),
            owned(&[
                ("unspec", 0),
                ("pad", 0),
                ("hdr", 1),
                ("healthy", 2),
                ("far", 10),
                ("next", 11),
            ])
        );
    }

    #[test]
    fn an_explicit_value_sets_the_attribute_count_again_after_16383() {
        let x = spec(
            r#"
name: sample
doc: A sample family.
attribute-sets:
  - name: health
    attributes:
      - { name: a, type: u32, value: 16383 }
      - { name: b, type: u32, value: 7 }
      - { name: c, type: u32 }
operations:
  list: []
"#,
        );

        assert_eq!(
            values(&x, "health"),
            owned(&[("a", 16383), ("b", 7), ("c", 8)])
        );
    }

    #[test]
    fn a_subset_takes_the_numbers_and_properties_of_its_base() {
        let x = spec(SETS);
        let resolved = Resolved::new(&x).unwrap();
        let healthy = resolved.set("some").unwrap().attribute("healthy").unwrap();

        assert_eq!(
            (
                values(&x, "some"),
                healthy.property(|x| x.r#type.as_ref()),
                healthy.property(|x| x.doc.as_deref()),
            ),
            (
                owned(&[("next", 11), ("healthy", 2)]),
                Some(&crate::spec::AttrType::U8),
                Some("Only here."),
            )
        );
    }

    #[test_case("{ name: next, value: 3 }", "attribute set `some`: attribute `next` has the value 3, but its base gives it 11" ; "a different value")]
    #[test_case("{ name: next, value: 11 }", "[(\"next\", 11), (\"healthy\", 2)]" ; "an equal value")]
    #[test_case("{ name: next }", "[(\"next\", 11), (\"healthy\", 2)]" ; "no value")]
    fn a_subset_value_that_differs_from_its_base_is_an_error(to: &str, outcome: &str) {
        let x = spec(&SETS.replacen("{ name: next }", to, 1));

        assert_eq!(
            Resolved::new(&x).map_or_else(
                |e| e.to_string(),
                |x| format!(
                    "{:?}",
                    x.set("some")
                        .unwrap()
                        .attributes()
                        .map(|x| (x.spec.name.as_str(), x.value))
                        .collect::<Vec<_>>()
                )
            ),
            outcome
        );
    }

    fn with_operation_e<T>(op: &str, f: impl Fn(&Op<'_, Strict>) -> T) -> T {
        let x = spec(&SETS.replacen("    - { name: c, doc: C. }\n", &format!("    - {op}\n"), 1));

        f(Resolved::new(&x).unwrap().operation("e").unwrap())
    }

    #[test_case("{ name: e, doc: E., do: { request: {} } }", Kind::Call ; "a do")]
    #[test_case("{ name: e, doc: E., do: { request: {} }, mcgrp: watch }", Kind::Call ; "a do with a multicast group")]
    #[test_case("{ name: e, doc: E., event: {} }", Kind::Event ; "an event")]
    #[test_case("{ name: e, doc: E., event: { attributes: [] } }", Kind::Event ; "an event with an empty list")]
    #[test_case("{ name: e, doc: E., attribute-set: health, event: { attributes: [ healthy ] } }", Kind::Event ; "an event with attributes")]
    #[test_case("{ name: e, doc: E., event: {}, mcgrp: watch }", Kind::Event ; "an event with a multicast group")]
    #[test_case("{ name: e, doc: E., event: {}, do: { request: {} } }", Kind::Call ; "an event with a do")]
    #[test_case("{ name: e, doc: E., event: {}, dump: { request: {} } }", Kind::Call ; "an event with a dump")]
    #[test_case("{ name: e, doc: E., event: {}, notify: a }", Kind::Notification ; "an event with a notification")]
    #[test_case("{ name: e, doc: E., notify: a, do: { request: {} } }", Kind::Notification ; "a notification with a do")]
    #[test_case("{ name: e, doc: E., notify: a }", Kind::Notification ; "a notification")]
    #[test_case("{ name: e, doc: E., dump: { request: {} } }", Kind::Call ; "a dump")]
    #[test_case("{ name: e, doc: E., notify: a, dump: { request: {} } }", Kind::Notification ; "a notification with a dump")]
    #[test_case("{ name: e, doc: E. }", Kind::Call ; "none of do, dump, notify and event")]
    fn notify_then_a_request_then_event_gives_the_kind_of_an_operation(op: &str, kind: Kind) {
        assert_eq!(with_operation_e(op, |x| x.kind()), kind);
    }

    #[test]
    fn unified_operations_count_from_1_and_restart_at_a_value() {
        let x = spec(SETS);

        let ops: Vec<_> = Resolved::new(&x)
            .unwrap()
            .operations()
            .map(|x| (x.spec.name.clone(), x.request, x.reply))
            .collect();

        assert_eq!(
            ops,
            [
                ("a".to_owned(), Some(1), Some(1)),
                ("b".to_owned(), Some(7), Some(7)),
                ("c".to_owned(), Some(8), Some(8)),
            ]
        );
    }

    #[test]
    fn directional_operations_count_each_direction() {
        let x = spec(
            r#"
name: sample
doc: A sample family.
attribute-sets: []
operations:
  enum-model: directional
  list:
    - { name: get, doc: G., do: { request: { value: 3 }, reply: { value: 5 } } }
    - { name: set, doc: S., do: { request: {} } }
    - { name: changed, doc: C., notify: get }
    - { name: put, doc: P., dump: { request: {}, reply: {} } }
"#,
        );

        let resolved = Resolved::new(&x).unwrap();

        let ops: Vec<_> = resolved
            .operations()
            .map(|x| (x.request, x.reply))
            .collect();

        assert_eq!(
            ops,
            [
                (Some(3), Some(5)),
                (Some(4), None),
                (None, Some(6)),
                (Some(5), Some(7)),
            ]
        );
    }

    #[test]
    fn a_directional_event_takes_its_number_from_the_reply_side() {
        let x = spec(
            r#"
name: sample
doc: A sample family.
attribute-sets: []
operations:
  enum-model: directional
  list:
    - { name: get, doc: G., do: { request: {}, reply: {} } }
    - { name: set, doc: S., do: { request: {} } }
    - { name: begin, doc: B., event: {} }
"#,
        );

        let begin = Resolved::new(&x)
            .unwrap()
            .operation("begin")
            .map(|x| (x.request, x.reply));

        assert_eq!(begin, Some((None, Some(2))));
    }

    #[test_case("unified", "[{ name: a, doc: A., value: 65535 }, { name: b, doc: B. }]", "operations: operation `b` has no value and comes after the largest value, 65535" ; "an operation after 65535")]
    #[test_case("unified", "[{ name: a, doc: A. }, { name: b, doc: B., value: 65535 }]", "[(Some(1), Some(1)), (Some(65535), Some(65535))]" ; "the last operation at 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: { value: 65535 } } }, { name: b, doc: B., do: { request: {} } }]", "operations: request of operation `b` has no value and comes after the largest value, 65535" ; "a request after 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: {} } }, { name: b, doc: B., do: { request: { value: 65535 } } }]", "[(Some(1), None), (Some(65535), None)]" ; "the last request at 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: {}, reply: { value: 65535 } } }, { name: b, doc: B., notify: a }]", "operations: reply of operation `b` has no value and comes after the largest value, 65535" ; "a notification after 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: {}, reply: {} } }, { name: b, doc: B., notify: a, value: 65535 }]", "[(Some(1), Some(1)), (None, Some(65535))]" ; "the last notification at 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: {}, reply: { value: 65535 } } }, { name: b, doc: B., do: { request: {}, reply: {} } }]", "operations: reply of operation `b` has no value and comes after the largest value, 65535" ; "a reply after 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: {}, reply: { value: 65535 } } }, { name: b, doc: B., do: { request: {} } }]", "[(Some(1), Some(65535)), (Some(2), None)]" ; "no reply after 65535")]
    #[test_case("unified", "[{ name: a, doc: A., value: 65535 }, { name: b, doc: B., value: 7 }, { name: c, doc: C. }]", "[(Some(65535), Some(65535)), (Some(7), Some(7)), (Some(8), Some(8))]" ; "an explicit operation value after 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: { value: 65535 } } }, { name: b, doc: B., do: { request: { value: 7 } } }, { name: c, doc: C., do: { request: {} } }]", "[(Some(65535), None), (Some(7), None), (Some(8), None)]" ; "an explicit request value after 65535")]
    #[test_case("directional", "[{ name: a, doc: A., do: { request: {}, reply: { value: 65535 } } }, { name: b, doc: B., notify: a, value: 7 }, { name: c, doc: C., do: { request: {}, reply: {} } }]", "[(Some(1), Some(65535)), (None, Some(7)), (Some(2), Some(8))]" ; "an explicit reply value after 65535")]
    fn only_an_operation_that_needs_a_number_past_65535_is_an_error(
        model: &str,
        list: &str,
        outcome: &str,
    ) {
        let x = spec(&format!(
            "name: sample\ndoc: A sample family.\nattribute-sets: []\noperations:\n  enum-model: {model}\n  list: {list}\n"
        ));

        assert_eq!(
            Resolved::new(&x).map_or_else(
                |e| e.to_string(),
                |x| format!(
                    "{:?}",
                    x.operations()
                        .map(|x| (x.request, x.reply))
                        .collect::<Vec<_>>()
                )
            ),
            outcome
        );
    }

    const NAMES: &str = r#"
name: sample
doc: A sample family.
definitions:
  - { name: hue, type: enum, entries: [ red, blue ] }
  - { name: tint, type: enum, entries: [ green ] }
  - { name: pair, type: struct, members: [ { name: left, type: u8 }, { name: right, type: u8 } ] }
  - { name: twin, type: struct, members: [ { name: top, type: u8 } ] }
mcast-groups:
  list: [ { name: watch }, { name: alarm } ]
attribute-sets:
  - name: health
    attributes:
      - { name: id, type: u32 }
      - { name: mode, type: u8 }
  - name: wealth
    attributes:
      - { name: cash, type: u32 }
  - name: some
    subset-of: health
    attributes:
      - { name: id }
      - { name: mode }
operations:
  enum-model: unified
  list:
    - { name: get, doc: G., do: { request: {} } }
    - { name: set, doc: S., do: { request: {} } }
"#;

    const UNIFIED: &str =
        "unified\n  list:\n    - { name: get, doc: G., do: { request: {} } }\n    - { name: set";

    const DIRECTIONAL: &str = "directional\n  list:\n    - { name: get, doc: G., do: { request: {} } }\n    - { name: get";

    #[test_case("name: tint,", "name: hue,", "definitions: definition `hue` occurs more than once" ; "a definition")]
    #[test_case("name: tint,", "name: wealth,", "resolved" ; "a definition with the name of an attribute set")]
    #[test_case("[ red, blue ]", "[ red, red ]", "definition `hue`: entry `red` occurs more than once" ; "an entry")]
    #[test_case("[ green ]", "[ red ]", "resolved" ; "an entry name that two enums share")]
    #[test_case("name: right", "name: left", "definition `pair`: member `left` occurs more than once" ; "a member")]
    #[test_case("name: top", "name: left", "resolved" ; "a member name that two structs share")]
    #[test_case("name: alarm", "name: watch", "multicast groups: multicast group `watch` occurs more than once" ; "a multicast group")]
    #[test_case("name: alarm", "name: get", "resolved" ; "a multicast group with the name of an operation")]
    #[test_case("name: wealth", "name: health", "attribute sets: attribute set `health` occurs more than once" ; "an attribute set")]
    #[test_case("name: some", "name: wealth", "attribute sets: attribute set `wealth` occurs more than once" ; "a subset with the name of a set")]
    #[test_case("name: mode, type: u8", "name: id, type: u8", "attribute set `health`: attribute `id` occurs more than once" ; "an attribute")]
    #[test_case("name: cash", "name: id", "resolved" ; "an attribute name that two sets share")]
    #[test_case("      - { name: mode }", "      - { name: id }", "attribute set `some`: attribute `id` occurs more than once" ; "a subset attribute")]
    #[test_case("subset-of: health", "subset-of: health", "resolved" ; "a subset that names the attributes of its base")]
    #[test_case("name: set, doc", "name: get, doc", "operations: operation `get` occurs more than once" ; "a unified operation")]
    #[test_case(UNIFIED, DIRECTIONAL, "operations: operation `get` occurs more than once" ; "a directional operation")]
    #[test_case("name: set, doc", "name: health, doc", "resolved" ; "an operation with the name of an attribute set")]
    fn a_repeated_name_in_one_list_is_an_error_that_names_it(from: &str, to: &str, outcome: &str) {
        let x = spec(&NAMES.replacen(from, to, 1));

        assert_eq!(
            Resolved::new(&x).map_or_else(|e| e.to_string(), |_| "resolved".to_owned()),
            outcome
        );
    }

    #[test_case("attribute-set: health", "attribute-set: wealth", "operation `a`: no attribute set `wealth`" ; "an operation set")]
    #[test_case("attributes: [ healthy ]", "attributes: [ wealthy ]", "operation `a`: no attribute `wealthy`" ; "a reply attribute")]
    #[test_case("subset-of: health", "subset-of: wealth", "attribute set `some`: no attribute set `wealth`" ; "a subset base")]
    #[test_case("{ name: next }", "{ name: last }", "attribute set `some`: no attribute `last`" ; "a subset attribute")]
    #[test_case("type: u8 }", "type: nest, nested-attributes: none }", "attribute `health.healthy`: no attribute set `none`" ; "a nest")]
    #[test_case("type: u8 }", "type: u8, enum: mode }", "attribute `health.healthy`: no definition `mode`" ; "an enum")]
    fn a_reference_to_nothing_is_an_error_that_names_it(from: &str, to: &str, message: &str) {
        let x = spec(&SETS.replacen(from, to, 1));

        let e = Resolved::new(&x).unwrap_err();

        assert_eq!(
            (matches!(e, Error::Reference { .. }), e.to_string()),
            (true, message.to_owned())
        );
    }
}
