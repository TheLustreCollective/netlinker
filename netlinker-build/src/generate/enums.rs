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
        .map(|x| x.and_then(|(x, v)| Ok((pascal(&x.name)?, v, x.name.as_str()))))
        .collect::<Result<Vec<_>, Error>>()?;

    let variants: Vec<_> = entries.iter().map(|(x, ..)| x).collect();
    let names = entries.iter().map(|(.., x)| x);

    let impls = wires.iter().map(|wire| {
        if let Some((x, v, _)) = entries.iter().find(|(_, v, _)| !fits(*v, wire)) {
            return Err(unsupported(
                "enum value wider than its attribute",
                format!("{}: `{x}` = {v} in {wire}", place()),
            ));
        }

        let (idents, values): (Vec<_>, Vec<_>) = entries
            .iter()
            .map(|(x, v, _)| (x, Literal::i64_unsuffixed(*v)))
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

        impl #name {
            /// The name of the entry as the spec writes it.
            #vis const fn name(self) -> &'static str {
                match self {
                    #(Self::#variants => #names,)*
                }
            }
        }

        #(#impls)*
    };

    Ok((name, tokens))
}

#[cfg(test)]
mod tests {
    use crate::{configure, spec::Spec};
    use insta::assert_snapshot;

    const SPEC: &str = r#"
name: sample
doc: A sample family.
definitions:
  - name: link-state
    type: enum
    entries: [up, { name: going-down, value: 7 }]
attribute-sets:
  - name: top
    attributes:
      - { name: state, type: u8, enum: link-state }
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: top
      do:
        reply:
          attributes: [state]
"#;

    #[test]
    fn an_enum_gives_the_spec_name_of_each_entry() {
        let spec: Spec = SPEC.parse().unwrap();
        let x = configure().generate(&spec).unwrap();

        let x = x
            .split("pub enum LinkState {")
            .nth(1)
            .and_then(|x| x.split("pub struct ").next())
            .unwrap();

        assert_snapshot!(x, @r#"

            Up,
            GoingDown,
        }
        impl LinkState {
            /// The name of the entry as the spec writes it.
            pub const fn name(self) -> &'static str {
                match self {
                    Self::Up => "up",
                    Self::GoingDown => "going-down",
                }
            }
        }
        impl ::core::convert::TryFrom<u8> for LinkState {
            type Error = u8;
            fn try_from(x: u8) -> ::core::result::Result<Self, u8> {
                match x {
                    0 => ::core::result::Result::Ok(Self::Up),
                    7 => ::core::result::Result::Ok(Self::GoingDown),
                    x => ::core::result::Result::Err(x),
                }
            }
        }
        impl ::core::convert::From<LinkState> for u8 {
            fn from(x: LinkState) -> Self {
                match x {
                    LinkState::Up => 0,
                    LinkState::GoingDown => 7,
                }
            }
        }
        #[derive(Clone, Debug, PartialEq)]
        "#);
    }
}
