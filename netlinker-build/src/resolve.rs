use crate::{
    Error,
    spec::{AttrSet, Attribute, Definition, EnumModel, Extension, Message, Operation, Spec},
};
use ordermap::{OrderMap, ordermap};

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

fn reference(place: String, kind: &'static str, name: &str) -> Error {
    Error::Reference {
        place,
        kind,
        name: name.to_owned(),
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

    fn numbered(spec: &'s AttrSet<X>) -> Self {
        let attributes = spec
            .attributes
            .iter()
            .scan(1, |next, x| {
                let value = x.value.unwrap_or(*next);

                *next = value.wrapping_add(1);

                Some((
                    x.name.as_str(),
                    Attr {
                        value,
                        spec: x,
                        base: x,
                    },
                ))
            })
            .collect();

        Self { spec, attributes }
    }

    fn subset(spec: &'s AttrSet<X>, base: &Self) -> Result<Self, Error> {
        let attributes = spec
            .attributes
            .iter()
            .map(|x| {
                let real = base.attributes.get(x.name.as_str()).ok_or_else(|| {
                    reference(
                        format!("attribute set `{}`", spec.name),
                        "attribute",
                        &x.name,
                    )
                })?;

                Ok((
                    x.name.as_str(),
                    Attr {
                        value: real.value,
                        spec: x,
                        base: real.base,
                    },
                ))
            })
            .collect::<Result<_, Error>>()?;

        Ok(Self { spec, attributes })
    }
}

impl<'s, X: Extension> Resolved<'s, X> {
    pub fn new(spec: &'s Spec<X>) -> Result<Self, Error> {
        let definitions: OrderMap<_, _> = spec
            .definitions
            .iter()
            .flatten()
            .map(|x| (x.name.as_str(), x))
            .collect();

        let mut sets = ordermap! {};

        for x in spec.attribute_sets.iter().filter(|x| x.subset_of.is_none()) {
            sets.insert(x.name.as_str(), Set::numbered(x));
        }

        for x in &spec.attribute_sets {
            if let Some(base) = &x.subset_of {
                let base = sets.get(base.as_str()).ok_or_else(|| {
                    reference(format!("attribute set `{}`", x.name), "attribute set", base)
                })?;

                let set = Set::subset(x, base)?;

                sets.insert(x.name.as_str(), set);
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
                let place = || format!("attribute `{}.{}`", set.spec.name, x.spec.name);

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
            }
        }

        for op in self.operations.values() {
            self.check_operation(op.spec)?;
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

fn operations<X: Extension>(spec: &Spec<X>) -> Result<OrderMap<&str, Op<'_, X>>, Error> {
    let list = &spec.operations.list;

    match spec.operations.enum_model {
        None | Some(EnumModel::Unified) => Ok(list
            .iter()
            .scan(1, |next, x| {
                let value = x.value.unwrap_or(*next);

                *next = value.wrapping_add(1);

                Some((
                    x.name.as_str(),
                    Op {
                        spec: x,
                        request: Some(value),
                        reply: Some(value),
                    },
                ))
            })
            .collect()),
        Some(EnumModel::Directional) => directional(list),
    }
}

fn directional<X: Extension>(list: &[Operation<X>]) -> Result<OrderMap<&str, Op<'_, X>>, Error> {
    let (mut request, mut reply) = (1_u16, 1_u16);

    let mut xs = ordermap! {};

    for x in list {
        let op = match (&x.r#do, &x.dump) {
            _ if x.notify.is_some() || x.event.is_some() => {
                reply = x.value.unwrap_or(reply);

                let op = Op {
                    spec: x,
                    request: None,
                    reply: Some(reply),
                };

                reply = reply.wrapping_add(1);

                op
            }
            (Some(mode), _) | (None, Some(mode)) => {
                let given =
                    |x: &Option<Message>| x.as_ref().and_then(|x| x.value).filter(|x| *x != 0);

                request = given(&mode.request).unwrap_or(request);
                reply = given(&mode.reply).unwrap_or(reply);

                let op = Op {
                    spec: x,
                    request: Some(request),
                    reply: mode.reply.is_some().then_some(reply),
                };

                request = request.wrapping_add(1);
                reply = reply.wrapping_add(u16::from(mode.reply.is_some()));

                op
            }
            (None, None) => {
                return Err(Error::Unnumbered {
                    place: format!("operation `{}`", x.name),
                });
            }
        };

        xs.insert(x.name.as_str(), op);
    }

    Ok(xs)
}

#[cfg(test)]
mod tests {
    use crate::{Error, resolve::Resolved, spec::Spec};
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
