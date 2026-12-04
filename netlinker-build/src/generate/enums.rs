use crate::{
    Error,
    generate::{names::pascal, rules::Rules, shape::unsupported},
    spec::Definition,
};
use ordermap::OrderSet;
use proc_macro2::{Ident, Literal, TokenStream};
use quote::quote;

fn fits(value: i64, wire: &Ident) -> bool {
    let value = i128::from(value);

    match wire.to_string().as_str() {
        "u8" => u8::try_from(value).is_ok(),
        "u16" => u16::try_from(value).is_ok(),
        "u32" => u32::try_from(value).is_ok(),
        "u64" => u64::try_from(value).is_ok(),
        "i8" => i8::try_from(value).is_ok(),
        "i16" => i16::try_from(value).is_ok(),
        "i32" => i32::try_from(value).is_ok(),
        _ => true,
    }
}

pub(crate) fn emit(
    rules: &Rules,
    def: &Definition,
    wires: &OrderSet<Ident>,
    vis: &TokenStream,
) -> Result<(Ident, TokenStream), Error> {
    let place = || format!("definition `{}`", def.name);
    let item = rules.item(&def.name, true);
    let name = item.rename.map_or_else(|| pascal(&def.name), Ok)?;
    let attrs = item.attrs;

    let entries = def
        .values()
        .ok_or_else(|| unsupported("value-start by name", place()))?
        .map(|x| x.and_then(|(x, v)| Ok((pascal(&x.name)?, v))))
        .collect::<Result<Vec<_>, Error>>()?;

    let variants = entries.iter().map(|(x, _)| x);

    let impls = wires.iter().map(|wire| {
        if let Some((x, v)) = entries.iter().find(|(_, v)| !fits(*v, wire)) {
            return Err(unsupported(
                "enum value wider than its attribute",
                format!("{}: `{x}` = {v} in {wire}", place()),
            ));
        }

        let (idents, values): (Vec<_>, Vec<_>) = entries
            .iter()
            .map(|(x, v)| (x, Literal::i64_unsuffixed(*v)))
            .unzip();

        Ok(quote! {
            impl ::core::convert::TryFrom<#wire> for #name {
                type Error = #wire;

                fn try_from(x: #wire) -> ::core::result::Result<Self, #wire> {
                    match x {
                        #(#values => ::core::result::Result::Ok(Self::#idents),)*
                        x => ::core::result::Result::Err(x),
                    }
                }
            }

            impl ::core::convert::From<#name> for #wire {
                fn from(x: #name) -> Self {
                    match x {
                        #(#name::#idents => #values,)*
                    }
                }
            }
        })
    });

    let impls = impls.collect::<Result<Vec<_>, Error>>()?;

    let tokens = quote! {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #(#attrs)*
        #vis enum #name {
            #(#variants,)*
        }

        #(#impls)*
    };

    Ok((name, tokens))
}
