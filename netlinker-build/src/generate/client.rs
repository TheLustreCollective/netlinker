use crate::{
    Error,
    generate::{
        names::{Taken, snake},
        record::{Records, lifetime},
        request::{Mode, Request},
    },
};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

fn method(
    records: &Records<'_>,
    x: &Request,
    mode: Mode,
    name: &Ident,
    vis: &TokenStream,
) -> TokenStream {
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
        #vis async fn #name #generics (&mut self #argument) -> ::core::result::Result<#reply, ::netlinker::Error> {
            self.inner.#call(#request).await
        }
    }
}

pub(crate) fn emit(
    records: &Records<'_>,
    client: &Ident,
    requests: &[Request],
    vis: &TokenStream,
) -> Result<TokenStream, Error> {
    let mut names = Taken::default();
    let mut methods = vec![];

    names.claim(&format_ident!("new"))?;

    for x in requests {
        for mode in &x.modes {
            let name = match mode {
                Mode::Do => snake(&x.operation)?,
                Mode::Dump => snake(&format!("{}-dump", x.operation))?,
            };

            names.claim(&name)?;

            methods.push(method(records, x, *mode, &name, vis));
        }
    }

    Ok(quote! {
        #vis struct #client<'c, T> {
            inner: &'c mut ::netlinker::Client<T>,
        }

        impl<'c, T: ::netlinker::Transport> #client<'c, T> {
            #vis fn new(inner: &'c mut ::netlinker::Client<T>) -> Self {
                Self { inner }
            }

            #(#methods)*
        }
    })
}
