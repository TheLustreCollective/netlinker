use crate::generate::shape::{Field, Kind};
use proc_macro2::{Literal, TokenStream};
use quote::quote;

fn put(set: &str, x: &Field, v: &TokenStream) -> TokenStream {
    let n = Literal::u16_unsuffixed(x.number);
    let attr = &x.attr;
    let fault = quote!(.map_err(|e| e.at(#set, #attr))?;);

    let scalar = |reader: &str, v: TokenStream| match reader {
        "uint" => quote!(::netlinker::put_uint(buf, #n, #v)),
        "sint" => quote!(::netlinker::put_sint(buf, #n, #v)),
        x if x.ends_with("_be") => quote!(::netlinker::put(buf, #n, &#v.to_be_bytes())),
        _ => quote!(::netlinker::put(buf, #n, &#v.to_ne_bytes())),
    };

    match &x.kind {
        Kind::Scalar {
            reader,
            wire,
            target,
        } => {
            let v = match target {
                Some(_) => quote!(#wire::from(#v)),
                None => v.clone(),
            };

            let call = scalar(&reader.to_string(), v);

            quote!(#call #fault)
        }
        Kind::Str(_) => quote!(::netlinker::put_str(buf, #n, #v) #fault),
        Kind::Bytes => quote!(::netlinker::put(buf, #n, #v) #fault),
        Kind::Flag => quote! {
            if #v {
                ::netlinker::put(buf, #n, &[]) #fault
            }
        },
        Kind::Nest { .. } => quote! {
            let nest = ::netlinker::Nest::begin(buf, #n);
            ::netlinker::Encode::encode(#v, buf)?;
            nest.end(buf) #fault
        },
    }
}

pub(crate) fn encode(name: &TokenStream, set: &str, fields: &[Field]) -> TokenStream {
    let buf = match fields.is_empty() {
        true => quote!(_),
        false => quote!(buf),
    };

    let puts = fields.iter().map(|x| {
        let ident = &x.ident;

        let nest = matches!(x.kind, Kind::Nest { .. });

        if x.optional {
            let one = put(set, x, &quote!(x));

            return match nest {
                true => quote!(if let ::core::option::Option::Some(x) = &self.#ident { #one }),
                false => quote!(if let ::core::option::Option::Some(x) = self.#ident { #one }),
            };
        }

        match (x.multi, nest) {
            (true, true) => {
                let one = put(set, x, &quote!(x));

                quote!(for x in &self.#ident { #one })
            }
            (true, false) => {
                let one = put(set, x, &quote!(x));

                quote!(for x in self.#ident.iter().copied() { #one })
            }
            (false, true) => put(set, x, &quote!(&self.#ident)),
            (false, false) => put(set, x, &quote!(self.#ident)),
        }
    });

    quote! {
        impl ::netlinker::Encode for #name {
            fn encode(&self, #buf: &mut ::std::vec::Vec<u8>) -> ::core::result::Result<(), ::netlinker::Error> {
                #(#puts)*

                ::core::result::Result::Ok(())
            }
        }
    }
}
