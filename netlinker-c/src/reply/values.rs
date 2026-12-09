use crate::{
    Error,
    place::Place,
    reply::field::{ByValue, Field},
    text::{Ident, unique},
};
use genco::{lang::c, prelude::*};

const FIXED: [&str; 4] = ["msg", "type", "nest", "err"];

pub(super) struct Values {
    put: Ident,
    nest: Ident,
    names: Vec<Ident>,
    parameters: Vec<c::Tokens>,
    statements: Vec<c::Tokens>,
}

impl Values {
    pub(super) fn new(
        path: &str,
        (set, tag): (&str, &Ident),
        fields: &[Field],
        one_of: bool,
    ) -> Result<Self, Error> {
        if one_of {
            return Err(Error::ValuesOneOf {
                path: path.to_owned(),
                set: set.to_owned(),
            });
        }

        let groups = fields
            .iter()
            .map(|x| x.by_value(path))
            .collect::<Result<Vec<ByValue>, Error>>()?;

        let names: Vec<Ident> = groups.iter().flat_map(|x| x.names.clone()).collect();

        let fixed = FIXED.map(|x| Ident::fixed(Place::Values(set.to_owned()), x));

        unique(fixed.into_iter().chain(names.iter().cloned()))?;

        Ok(Self {
            put: tag.between("", "_put_values"),
            nest: tag.between("", "_nest_values"),
            names,
            parameters: groups.iter().flat_map(|x| x.parameters.clone()).collect(),
            statements: groups.into_iter().map(|x| x.statement).collect(),
        })
    }

    pub(super) fn names(&self) -> impl Iterator<Item = Ident> {
        [self.put.clone(), self.nest.clone()].into_iter()
    }

    pub(super) fn render(&self) -> c::Tokens {
        let put = &self.put;
        let parameters = quote!($(for x in &self.parameters join (, ) => $x));
        let arguments = quote!($(for x in &self.names join (, ) => $x));

        quote! {
            static __always_inline int $put(struct sk_buff *msg, $(&parameters))
            {
                int err;

                $(for x in &self.statements join ($['\n']) => $x)

                return 0;
            }

            static __always_inline int $(&self.nest)(struct sk_buff *msg, int type, $parameters)
            {
                struct nlattr *nest = nla_nest_start(msg, type);
                int err;

                if (!nest)
                    return -EMSGSIZE;

                err = $put(msg, $arguments);

                if (err < 0) {
                    nla_nest_cancel(msg, nest);

                    return err;
                }

                nla_nest_end(msg, nest);

                return 0;
            }
        }
    }
}
