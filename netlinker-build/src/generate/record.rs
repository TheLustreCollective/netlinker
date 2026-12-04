use crate::{
    Error, Unknown,
    generate::shape::{Field, Kind, shape, unsupported},
    resolve::{Resolved, Set},
    spec::{AttrType, Extension},
};
use ordermap::{OrderMap, OrderSet};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::quote;

pub(crate) struct Record {
    name: Ident,
    set: String,
    fields: Vec<Field>,
    pads: OrderSet<u16>,
}

#[derive(Default)]
pub(crate) struct Records {
    records: OrderMap<String, Record>,
    pub(crate) enums: OrderMap<String, OrderSet<Ident>>,
}

fn reserved(x: &Field) -> Result<(), Error> {
    match x.ident == "attr" || x.ident == "payload" {
        true => Err(Error::Collision {
            name: x.ident.to_string(),
        }),
        false => Ok(()),
    }
}

impl Records {
    pub(crate) fn add<X: Extension>(
        &mut self,
        family: &Resolved<'_, X>,
        name: Ident,
        set: &Set<'_, X>,
        attrs: &[&str],
    ) -> Result<(), Error> {
        self.nested(family, name, set, attrs, &mut vec![])
    }

    fn nested<X: Extension>(
        &mut self,
        family: &Resolved<'_, X>,
        name: Ident,
        set: &Set<'_, X>,
        attrs: &[&str],
        stack: &mut Vec<String>,
    ) -> Result<(), Error> {
        let set_name = set.spec.name.as_str();
        let mut fields = vec![];
        let mut pads = OrderSet::new();

        for x in set.attributes() {
            if x.property(|x| x.r#type.as_ref()) == Some(&AttrType::Pad) {
                pads.insert(x.value);
            }
        }

        for attr in attrs {
            let x = set.attribute(attr).ok_or_else(|| Error::Reference {
                place: format!("attribute set `{set_name}`"),
                kind: "attribute",
                name: (*attr).to_owned(),
            })?;

            if let Some(field) = shape(family, set_name, x)? {
                reserved(&field)?;
                _ = pads.swap_remove(&field.number);
                fields.push(field);
            }
        }

        let key = name.to_string();

        if let Some(x) = self.records.get(&key) {
            let same = x.set == set_name
                && x.fields
                    .iter()
                    .map(|x| &x.attr)
                    .eq(fields.iter().map(|x| &x.attr));

            return match same {
                true => Ok(()),
                false => Err(Error::Collision { name: key }),
            };
        }

        for x in &fields {
            if let Kind::Enum { def, wire, .. } = &x.kind {
                self.enums
                    .entry(def.clone())
                    .or_default()
                    .insert(wire.clone());
            }
        }

        let nests: Vec<(String, Ident)> = fields
            .iter()
            .filter_map(|x| match &x.kind {
                Kind::Nest { set, record } => Some((set.clone(), record.clone())),
                _ => None,
            })
            .collect();

        self.records.insert(
            key,
            Record {
                name,
                set: set_name.to_owned(),
                fields,
                pads,
            },
        );

        stack.push(set_name.to_owned());

        for (nested, record) in nests {
            if stack.contains(&nested) {
                return Err(unsupported(
                    "recursive nest",
                    format!("attribute set `{nested}`"),
                ));
            }

            let inner = family.set(&nested).ok_or_else(|| Error::Reference {
                place: format!("attribute set `{set_name}`"),
                kind: "attribute set",
                name: nested.clone(),
            })?;

            let attrs: Vec<&str> = inner
                .attributes()
                .filter(|x| {
                    !matches!(
                        x.property(|x| x.r#type.as_ref()),
                        Some(AttrType::Unused | AttrType::Pad)
                    )
                })
                .map(|x| x.spec.name.as_str())
                .collect();

            self.nested(family, record, inner, &attrs, stack)?;
        }

        stack.pop();

        Ok(())
    }

    fn borrows(&self, name: &Ident) -> bool {
        self.records.get(&name.to_string()).is_some_and(|x| {
            x.fields.iter().any(|x| match &x.kind {
                Kind::Str | Kind::Bytes => true,
                Kind::Nest { record, .. } => self.borrows(record),
                Kind::Scalar { .. } | Kind::Enum { .. } | Kind::Flag => false,
            })
        })
    }

    pub(crate) fn lifetime(&self, name: &Ident) -> TokenStream {
        match self.borrows(name) {
            true => quote!(<'a>),
            false => quote!(),
        }
    }

    pub(crate) fn emit(&self, unknown: Unknown) -> TokenStream {
        self.records
            .values()
            .map(|x| self.record(x, unknown))
            .collect()
    }

    fn field_type(&self, x: &Field) -> TokenStream {
        let one = match &x.kind {
            Kind::Scalar { wire, .. } => quote!(#wire),
            Kind::Enum { name, .. } => quote!(#name),
            Kind::Str => quote!(&'a str),
            Kind::Bytes => quote!(&'a [u8]),
            Kind::Flag => quote!(bool),
            Kind::Nest { record, .. } => {
                let lifetime = self.lifetime(record);

                quote!(#record #lifetime)
            }
        };

        match x.multi {
            true => quote!(::std::vec::Vec<#one>),
            false => one,
        }
    }

    fn record(&self, x: &Record, unknown: Unknown) -> TokenStream {
        let name = &x.name;
        let set = &x.set;
        let lifetime = self.lifetime(name);

        let fields = x.fields.iter().map(|x| {
            let ident = &x.ident;
            let ty = self.field_type(x);

            quote!(pub #ident: #ty)
        });

        let slots = x.fields.iter().map(|x| {
            let ident = &x.ident;
            let attr = &x.attr;

            match x.multi {
                true => quote!(let mut #ident = ::netlinker::List::new(#set, #attr);),
                false => quote!(let mut #ident = ::netlinker::Slot::new(#set, #attr);),
            }
        });

        let arms = x.fields.iter().map(|x| {
            let ident = &x.ident;
            let number = Literal::u16_unsuffixed(x.number);

            let read = match &x.kind {
                Kind::Nest { record, .. } => {
                    let value = quote!(<#record as ::netlinker::Decode>::decode(attr.bytes())?);

                    return match x.multi {
                        true => quote!(#number => #ident.set(#value),),
                        false => quote!(#number => #ident.set(#value)?,),
                    };
                }
                Kind::Bytes => return quote!(#number => #ident.set(attr.bytes())?,),
                Kind::Str => quote!(attr.str()),
                Kind::Flag => quote!(attr.flag()),
                Kind::Scalar { reader, .. } => quote!(attr.#reader()),
                Kind::Enum { reader, .. } => quote!(attr.#reader().and_then(::netlinker::convert)),
            };

            quote!(#number => #ident.put(#read)?,)
        });

        let pads = (!x.pads.is_empty()).then(|| {
            let pads = x.pads.iter().map(|x| Literal::u16_unsuffixed(*x));

            quote!(#(#pads)|* => {})
        });

        let other = match unknown {
            Unknown::Deny => {
                quote!(kind => return ::core::result::Result::Err(::netlinker::Error::Unknown { set: #set, kind }))
            }
            Unknown::Ignore => quote!(_ => {}),
        };

        let inits = x.fields.iter().map(|x| {
            let ident = &x.ident;

            match (&x.kind, x.multi) {
                (_, true) => quote!(#ident: #ident.into_vec()),
                (Kind::Flag, false) => quote!(#ident: #ident.present()),
                (_, false) => quote!(#ident: #ident.required()?),
            }
        });

        quote! {
            #[derive(Clone, Debug, PartialEq)]
            pub struct #name #lifetime {
                #(#fields,)*
            }

            impl<'a> ::netlinker::Decode<'a> for #name #lifetime {
                fn decode(payload: &'a [u8]) -> ::core::result::Result<Self, ::netlinker::Error> {
                    #(#slots)*

                    for attr in ::netlinker::Attrs::new(#set, payload) {
                        let attr = attr?;

                        match attr.kind() {
                            #(#arms)*
                            #pads
                            #other,
                        }
                    }

                    ::core::result::Result::Ok(Self {
                        #(#inits,)*
                    })
                }
            }
        }
    }
}
