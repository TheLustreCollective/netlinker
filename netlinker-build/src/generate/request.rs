use crate::generate::{
    encode::encode,
    record::{Records, lifetime},
    shape::Field,
};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::{format_ident, quote};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Do,
    Dump,
}

pub(crate) struct Request {
    pub(crate) name: Ident,
    pub(crate) operation: String,
    pub(crate) set: String,
    pub(crate) fields: Vec<Field>,
    pub(crate) reply: Option<Ident>,
    pub(crate) command: u8,
    pub(crate) modes: Vec<Mode>,
    pub(crate) ack: bool,
    pub(crate) attrs: Vec<TokenStream>,
}

impl Request {
    pub(crate) fn emit(&self, records: &Records, family: &Ident, vis: &TokenStream) -> TokenStream {
        let name = &self.name;
        let attrs = &self.attrs;
        let command = Literal::u8_unsuffixed(self.command);
        let borrows = records.borrows(&self.fields);
        let own = lifetime(borrows, quote!('a));

        let ty = match borrows {
            true => quote!(#name<'_>),
            false => quote!(#name),
        };

        let body = match self.fields.is_empty() {
            true => quote!(;),
            false => {
                let fields = self.fields.iter().map(|x| {
                    let ident = &x.ident;
                    let ty = records.field_type(x);
                    let attrs = &x.attrs;

                    quote!(#(#attrs)* #vis #ident: #ty)
                });

                quote!({ #(#fields,)* })
            }
        };

        let reply = match &self.reply {
            Some(x) => {
                let lifetime = lifetime(records.borrows_record(x), quote!('r));

                quote!(#x #lifetime)
            }
            None => quote!(()),
        };

        let encode = encode(&ty, &self.set, &self.fields);

        let modes = self.modes.iter().map(|x| {
            let mode = format_ident!(
                "{}",
                match x {
                    Mode::Do => "Do",
                    Mode::Dump => "Dump",
                }
            );

            match (x, self.ack) {
                (Mode::Do, false) => {
                    quote!(impl ::netlinker::#mode for #ty { const ACK: bool = false; })
                }
                _ => quote!(impl ::netlinker::#mode for #ty {}),
            }
        });

        quote! {
            #[derive(Clone, Debug, PartialEq)]
            #(#attrs)*
            #vis struct #name #own #body

            #encode

            impl ::netlinker::Request for #ty {
                type Family = #family;
                type Reply<'r> = #reply;
                const COMMAND: u8 = #command;
            }

            #(#modes)*
        }
    }
}
