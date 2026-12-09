mod one_of;

use crate::{
    Error, Unknown,
    generate::{
        encode::encode,
        record::one_of::OneOf,
        rules::{Rules, Side},
        shape::{Ending, Field, Kind, shape, unsupported},
    },
    resolve::{Resolved, Set},
    spec::{AttrType, Extension},
};
use ordermap::{OrderMap, OrderSet, ordermap, orderset};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::quote;

pub(crate) struct Record {
    name: Ident,
    set: String,
    fields: Vec<Field>,
    pads: OrderSet<u16>,
    attrs: Vec<TokenStream>,
    one_of: Option<OneOf>,
}

pub(crate) struct Records<'r> {
    pub(crate) rules: &'r Rules,
    records: OrderMap<String, Record>,
    pub(crate) enums: OrderMap<String, OrderSet<Ident>>,
    encodable: OrderSet<String>,
}

fn lifetime_of(name: &Ident, lifetime: &TokenStream) -> TokenStream {
    match lifetime.is_empty() {
        true => quote!(#name),
        false => quote!(#name<'_>),
    }
}

pub(crate) fn lifetime(borrows: bool, name: TokenStream) -> TokenStream {
    match borrows {
        true => quote!(<#name>),
        false => quote!(),
    }
}

fn nests(fields: &[Field]) -> impl Iterator<Item = String> {
    fields.iter().filter_map(|x| match &x.kind {
        Kind::Nest { record, .. } => Some(record.to_string()),
        _ => None,
    })
}

fn reserved(x: &Field) -> Result<(), Error> {
    match x.ident == "attr" || x.ident == "payload" {
        true => Err(Error::Collision {
            name: x.ident.to_string(),
        }),
        false => Ok(()),
    }
}

impl<'r> Records<'r> {
    pub(crate) fn new(rules: &'r Rules) -> Self {
        Self {
            rules,
            records: ordermap! {},
            enums: ordermap! {},
            encodable: orderset! {},
        }
    }

    pub(crate) fn add<X: Extension>(
        &mut self,
        family: &Resolved<'_, X>,
        name: Ident,
        op: &str,
        set: &Set<'_, X>,
        attrs: &[&str],
    ) -> Result<(), Error> {
        let fields = self.fields(family, set, attrs, Some((op, Side::Reply)), &mut vec![])?;
        let attrs = self.rules.item(op, false).attrs;

        self.insert(name, set, fields, attrs, None)
    }

    pub(crate) fn fields<X: Extension>(
        &mut self,
        family: &Resolved<'_, X>,
        set: &Set<'_, X>,
        attrs: &[&str],
        op: Option<(&str, Side)>,
        stack: &mut Vec<String>,
    ) -> Result<Vec<Field>, Error> {
        let set_name = set.spec.name.as_str();
        let mut fields = vec![];

        stack.push(set_name.to_owned());

        for attr in attrs {
            let x = set.attribute(attr).ok_or_else(|| Error::Reference {
                place: format!("attribute set `{set_name}`"),
                kind: "attribute",
                name: (*attr).to_owned(),
            })?;

            let Some(field) = shape(family, self.rules, op, set_name, x)? else {
                continue;
            };

            reserved(&field)?;

            match (&field.kind, &field.def) {
                (Kind::Scalar { wire, .. }, Some(def)) => {
                    self.enums
                        .entry(def.clone())
                        .or_default()
                        .insert(wire.clone());
                }
                (
                    Kind::Nest {
                        set: nested,
                        record,
                    },
                    _,
                ) => {
                    self.nest(family, nested, record.clone(), stack)?;
                }
                _ => {}
            }

            fields.push(field);
        }

        stack.pop();

        Ok(fields)
    }

    fn nest<X: Extension>(
        &mut self,
        family: &Resolved<'_, X>,
        nested: &str,
        record: Ident,
        stack: &mut Vec<String>,
    ) -> Result<(), Error> {
        if stack.iter().any(|x| x == nested) {
            return Err(unsupported(
                "recursive nest",
                format!("attribute set `{nested}`"),
            ));
        }

        let inner = family.set(nested).ok_or_else(|| Error::Reference {
            place: "nest".to_owned(),
            kind: "attribute set",
            name: nested.to_owned(),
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

        let fields = self.fields(family, inner, &attrs, None, stack)?;
        let attrs = self.rules.item(nested, false).attrs;

        let one_of = self
            .rules
            .one_of(nested)
            .then(|| OneOf::new(&record, nested, &fields))
            .transpose()?;

        self.insert(record, inner, fields, attrs, one_of)
    }

    fn insert<X: Extension>(
        &mut self,
        name: Ident,
        set: &Set<'_, X>,
        fields: Vec<Field>,
        attrs: Vec<TokenStream>,
        one_of: Option<OneOf>,
    ) -> Result<(), Error> {
        let set_name = set.spec.name.as_str();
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

        let pads = set
            .attributes()
            .filter(|x| x.property(|x| x.r#type.as_ref()) == Some(&AttrType::Pad))
            .map(|x| x.value)
            .filter(|x| fields.iter().all(|f| f.number != *x))
            .collect();

        self.records.insert(
            key,
            Record {
                name,
                set: set_name.to_owned(),
                fields,
                pads,
                attrs,
                one_of,
            },
        );

        Ok(())
    }

    pub(crate) fn encodable(&mut self, fields: &[Field]) {
        self.mark(nests(fields).collect());
    }

    pub(crate) fn encodable_record(&mut self, name: &Ident) {
        self.mark(vec![name.to_string()]);
    }

    fn mark(&mut self, mut todo: Vec<String>) {
        while let Some(name) = todo.pop() {
            if let Some(x) = self.records.get(&name)
                && self.encodable.insert(name)
            {
                todo.extend(nests(&x.fields));
            }
        }
    }

    pub(crate) fn borrows(&self, fields: &[Field]) -> bool {
        fields.iter().any(|x| match &x.kind {
            Kind::Str(_) | Kind::Bytes => true,
            Kind::Nest { record, .. } => self.borrows_record(record),
            Kind::Scalar { .. } | Kind::Flag => false,
        })
    }

    pub(crate) fn borrows_record(&self, name: &Ident) -> bool {
        self.records
            .get(&name.to_string())
            .is_some_and(|x| self.borrows(&x.fields))
    }

    fn lifetime(&self, name: &Ident) -> TokenStream {
        lifetime(self.borrows_record(name), quote!('a))
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &Ident> {
        self.records
            .values()
            .flat_map(|x| core::iter::once(&x.name).chain(x.one_of.as_ref().map(OneOf::name)))
    }

    pub(crate) fn emit(&self, unknown: Unknown, vis: &TokenStream) -> TokenStream {
        self.records
            .values()
            .map(|x| self.record(x, unknown, vis))
            .collect()
    }

    fn payload_type(&self, x: &Field) -> TokenStream {
        match &x.kind {
            Kind::Scalar {
                target: Some(ty), ..
            } => ty.clone(),
            Kind::Scalar { wire, .. } => quote!(#wire),
            Kind::Str(_) => quote!(&'a str),
            Kind::Bytes => quote!(&'a [u8]),
            Kind::Flag => quote!(bool),
            Kind::Nest { record, .. } => {
                let lifetime = self.lifetime(record);

                quote!(#record #lifetime)
            }
        }
    }

    pub(crate) fn field_type(&self, x: &Field) -> TokenStream {
        let one = self.payload_type(x);

        match (x.multi, x.optional) {
            (true, _) => quote!(::std::vec::Vec<#one>),
            (false, true) => quote!(::core::option::Option<#one>),
            (false, false) => one,
        }
    }

    fn record(&self, x: &Record, unknown: Unknown, vis: &TokenStream) -> TokenStream {
        let lifetime = self.lifetime(&x.name);
        let declaration = self.declaration(x, &lifetime, vis);
        let decode = decode(x, &lifetime, unknown);

        let encode = self
            .encodable
            .contains(&x.name.to_string())
            .then(|| encode(&lifetime_of(&x.name, &lifetime), &x.set, &x.fields));

        let one_of = x
            .one_of
            .as_ref()
            .map(|one_of| self.one_of(x, one_of, &lifetime, vis));

        quote! {
            #declaration
            #decode
            #encode
            #one_of
        }
    }

    fn declaration(&self, x: &Record, lifetime: &TokenStream, vis: &TokenStream) -> TokenStream {
        let name = &x.name;
        let attrs = &x.attrs;

        let fields = x.fields.iter().map(|x| {
            let ident = &x.ident;
            let ty = self.field_type(x);
            let attrs = &x.attrs;

            quote!(#(#attrs)* #vis #ident: #ty)
        });

        quote! {
            #[derive(Clone, Debug, PartialEq)]
            #(#attrs)*
            #vis struct #name #lifetime {
                #(#fields,)*
            }
        }
    }
}

fn slot(set: &str, x: &Field) -> TokenStream {
    let ident = &x.ident;
    let attr = &x.attr;

    match x.multi {
        true => quote!(let mut #ident = ::netlinker::List::new(#set, #attr);),
        false => quote!(let mut #ident = ::netlinker::Slot::new(#set, #attr);),
    }
}

fn arm(x: &Field) -> TokenStream {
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
        Kind::Str(Ending::Nul) => quote!(attr.str()),
        Kind::Str(Ending::NulOrNothing) => quote!(attr.str_unterminated_ok()),
        Kind::Flag => quote!(attr.flag()),
        Kind::Scalar {
            reader,
            target: Some(_),
            ..
        } => quote!(attr.#reader().and_then(::netlinker::convert)),
        Kind::Scalar { reader, .. } => quote!(attr.#reader()),
    };

    quote!(#number => #ident.put(#read)?,)
}

fn pad_arm(pads: &OrderSet<u16>) -> Option<TokenStream> {
    (!pads.is_empty()).then(|| {
        let pads = pads.iter().map(|x| Literal::u16_unsuffixed(*x));

        quote!(#(#pads)|* => {})
    })
}

fn unknown_arm(unknown: Unknown, set: &str) -> TokenStream {
    match unknown {
        Unknown::Deny => {
            quote!(kind => return ::core::result::Result::Err(::netlinker::Error::Unknown { set: #set, kind }))
        }
        Unknown::Ignore => quote!(_ => {}),
    }
}

fn init(x: &Field) -> TokenStream {
    let ident = &x.ident;

    match (&x.kind, x.multi, x.optional) {
        (_, true, _) => quote!(#ident: #ident.into_vec()),
        (Kind::Flag, false, _) => quote!(#ident: #ident.present()),
        (_, false, true) => quote!(#ident: #ident.optional()),
        (_, false, false) => quote!(#ident: #ident.required()?),
    }
}

fn decode(x: &Record, lifetime: &TokenStream, unknown: Unknown) -> TokenStream {
    let name = &x.name;
    let set = &x.set;
    let slots = x.fields.iter().map(|x| slot(set, x));
    let arms = x.fields.iter().map(arm);
    let pads = pad_arm(&x.pads);
    let other = unknown_arm(unknown, set);
    let inits = x.fields.iter().map(init);

    quote! {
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
