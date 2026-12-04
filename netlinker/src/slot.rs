use crate::{Error, Fault};

pub struct Slot<T> {
    set: &'static str,
    attr: &'static str,
    value: Option<T>,
}

impl<T> Slot<T> {
    pub const fn new(set: &'static str, attr: &'static str) -> Self {
        Self {
            set,
            attr,
            value: None,
        }
    }

    pub fn put(&mut self, x: Result<T, Fault>) -> Result<(), Error> {
        self.set(x.map_err(|e| e.at(self.set, self.attr))?)
    }

    pub fn set(&mut self, x: T) -> Result<(), Error> {
        match self.value.replace(x) {
            None => Ok(()),
            Some(_) => Err(Error::Duplicate {
                set: self.set,
                attr: self.attr,
            }),
        }
    }

    pub fn required(self) -> Result<T, Error> {
        self.value.ok_or(Error::Missing {
            set: self.set,
            attr: self.attr,
        })
    }

    pub fn optional(self) -> Option<T> {
        self.value
    }
}

impl Slot<()> {
    pub fn present(self) -> bool {
        self.value.is_some()
    }
}

pub struct List<T> {
    set: &'static str,
    attr: &'static str,
    values: Vec<T>,
}

impl<T> List<T> {
    pub const fn new(set: &'static str, attr: &'static str) -> Self {
        Self {
            set,
            attr,
            values: vec![],
        }
    }

    pub fn put(&mut self, x: Result<T, Fault>) -> Result<(), Error> {
        self.values.push(x.map_err(|e| e.at(self.set, self.attr))?);

        Ok(())
    }

    pub fn set(&mut self, x: T) {
        self.values.push(x);
    }

    pub fn into_vec(self) -> Vec<T> {
        self.values
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, Fault, List, Slot};

    #[test]
    fn a_second_value_is_a_duplicate() {
        let mut x = Slot::new("import", "state");

        x.put(Ok(1)).unwrap();

        assert_eq!(
            x.put(Ok(2)),
            Err(Error::Duplicate {
                set: "import",
                attr: "state",
            })
        );
    }

    #[test]
    fn an_empty_slot_is_missing_when_required() {
        let x = Slot::<u32>::new("import", "state");

        assert_eq!(
            x.required(),
            Err(Error::Missing {
                set: "import",
                attr: "state",
            })
        );
    }

    #[test]
    fn a_fault_names_the_attribute_of_the_slot() {
        let mut x = Slot::<u32>::new("import", "state");

        assert_eq!(
            x.put(Err(Fault::Refused { value: 9 })),
            Err(Error::Refused {
                set: "import",
                attr: "state",
                value: 9,
            })
        );
    }

    #[test]
    fn a_flag_is_present_after_one_put() {
        let mut x = Slot::new("import", "inactive");

        x.put(Ok(())).unwrap();

        assert!(x.present());
    }

    #[test]
    fn a_new_flag_is_absent() {
        assert!(!Slot::<()>::new("import", "inactive").present());
    }

    #[test]
    fn a_list_keeps_the_wire_order() {
        let mut x = List::new("set", "addr");

        x.put(Ok(2)).unwrap();
        x.set(1);

        assert_eq!(x.into_vec(), [2, 1]);
    }
}
