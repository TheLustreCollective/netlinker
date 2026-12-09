use super::{Field, Flow, Form, Value};
use crate::{Error, text::Ident};
use genco::{lang::c, prelude::*};

pub(in crate::reply) struct ByValue {
    pub(in crate::reply) names: Vec<Ident>,
    pub(in crate::reply) parameters: Vec<c::Tokens>,
    pub(in crate::reply) statement: c::Tokens,
}

impl Field {
    fn flat(&self, path: &str, shape: &'static str) -> Error {
        Error::ValuesNotFlat {
            path: path.to_owned(),
            place: self.name.place().to_string(),
            shape,
        }
    }

    fn value(&self, path: &str) -> Result<(Vec<(Ident, c::Tokens)>, c::Tokens), Error> {
        let name = &self.name;

        match (&self.form, &self.value) {
            (Form::List(_), _) => Err(self.flat(path, "a list")),
            (_, Value::Nest { .. }) => Err(self.flat(path, "a nest")),
            (_, Value::Binary(_)) => {
                let len = name.between("", "_len");
                let put = quote!(nla_put(msg, $(&self.constant), $(&len), $name));

                Ok((
                    vec![
                        (name.clone(), quote!(const void *$name)),
                        (len.clone(), quote!(u16 $(&len))),
                    ],
                    quote!($name ? $put : -EINVAL),
                ))
            }
            (_, x) => Ok((
                vec![(name.clone(), x.member().declare(name))],
                self.required(&quote!($name)),
            )),
        }
    }

    pub(in crate::reply) fn by_value(&self, path: &str) -> Result<ByValue, Error> {
        let (value, put) = self.value(path)?;

        let (parameters, put) = match (self.optional(), self.value.pointer()) {
            (true, pointer) => {
                let has = self.name.between("has_", "");

                let put = match pointer {
                    true => quote!($(&has) ? ($put) : 0),
                    false => quote!($(&has) ? $put : 0),
                };

                (
                    [(has.clone(), quote!(bool $(&has)))]
                        .into_iter()
                        .chain(value)
                        .collect(),
                    put,
                )
            }
            (false, _) => (value, put),
        };

        let (names, parameters) = parameters.into_iter().unzip();

        Ok(ByValue {
            names,
            parameters,
            statement: quote! {
                err = $put;

                if (err < 0)
                    return err;
            },
        })
    }

    pub(in crate::reply) const fn nests(&self) -> Option<&Ident> {
        match (&self.form, &self.value) {
            (Form::List(Flow::Values(_)), _) => None,
            (_, Value::Nest { record, .. }) => Some(record),
            (_, _) => None,
        }
    }
}
