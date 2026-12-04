use crate::{
    Error,
    generate::{
        names::snake,
        record::{Records, lifetime},
        request::{Mode, Request},
    },
};
use ordermap::orderset;
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

fn method(records: &Records<'_>, x: &Request, mode: Mode, name: &Ident) -> TokenStream {
    let ty = &x.name;

    let (generics, request_ty) = match (records.borrows(&x.fields), mode) {
        (false, _) => (quote!(), quote!(#ty)),
        (true, Mode::Do) => (quote!(), quote!(#ty<'_>)),
        (true, Mode::Dump) => (quote!(<'r>), quote!(#ty<'r>)),
    };

    let (argument, request) = match x.fields.is_empty() {
        true => (quote!(), quote!(&#ty)),
        false => (quote!(, request: &#request_ty), quote!(request)),
    };

    let (call, reply) = match (mode, &x.reply) {
        (Mode::Do, Some(reply)) => {
            let lifetime = lifetime(records.borrows_record(reply), quote!('_));

            (quote!(call), quote!(#reply #lifetime))
        }
        (Mode::Do, None) => (quote!(call), quote!(())),
        (Mode::Dump, _) => (
            quote!(dump),
            quote!(::netlinker::Replies<'_, T, #request_ty>),
        ),
    };

    quote! {
        pub async fn #name #generics (&mut self #argument) -> ::core::result::Result<#reply, ::netlinker::Error> {
            self.inner.#call(#request).await
        }
    }
}

pub(crate) fn emit(
    records: &Records<'_>,
    enums: &[Ident],
    family: &Ident,
    requests: &[Request],
) -> Result<TokenStream, Error> {
    let client = format_ident!("{family}Client");

    let taken = records.names().any(|x| client == x)
        || enums.contains(&client)
        || requests.iter().any(|x| x.name == client)
        || *family == client;

    if taken {
        return Err(Error::Collision {
            name: client.to_string(),
        });
    }

    let mut names = orderset! { "new".to_owned() };
    let mut methods = vec![];

    for x in requests {
        for mode in &x.modes {
            let name = match mode {
                Mode::Do => snake(&x.operation)?,
                Mode::Dump => snake(&format!("{}-dump", x.operation))?,
            };

            if !names.insert(name.to_string()) {
                return Err(Error::Collision {
                    name: name.to_string(),
                });
            }

            methods.push(method(records, x, *mode, &name));
        }
    }

    Ok(quote! {
        pub struct #client<'c, T> {
            inner: &'c mut ::netlinker::Client<T>,
        }

        impl<'c, T: ::netlinker::Transport> #client<'c, T> {
            pub fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
                Self { inner }
            }

            #(#methods)*
        }
    })
}
