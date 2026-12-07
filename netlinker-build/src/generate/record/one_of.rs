use crate::{
    Error,
    generate::{
        names::{Taken, pascal},
        record::{Record, Records},
        shape::{Field, unsupported},
    },
};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::{format_ident, quote};
use syn::ext::IdentExt;

pub(super) struct OneOf {
    name: Ident,
    variants: Vec<Ident>,
}

impl OneOf {
    pub(super) fn new(record: &Ident, set: &str, fields: &[Field]) -> Result<Self, Error> {
        let mut taken = Taken::default();

        let variants = fields
            .iter()
            .map(|x| {
                if !x.optional {
                    return Err(unsupported(
                        "one_of on an attribute that is not optional",
                        format!("attribute `{set}.{}`", x.attr),
                    ));
                }

                let variant = pascal(&x.ident.unraw().to_string())?;

                taken.claim(&variant)?;

                Ok(variant)
            })
            .collect::<Result<_, Error>>()?;

        Ok(Self {
            name: format_ident!("{record}OneOf"),
            variants,
        })
    }

    pub(super) const fn name(&self) -> &Ident {
        &self.name
    }
}

impl Records<'_> {
    pub(super) fn one_of(
        &self,
        x: &Record,
        one_of: &OneOf,
        lifetime: &TokenStream,
        vis: &TokenStream,
    ) -> TokenStream {
        let record = &x.name;
        let set = &x.set;
        let attrs = &x.attrs;
        let OneOf { name, variants } = one_of;
        let count = Literal::usize_unsuffixed(variants.len());
        let idents = x.fields.iter().map(|x| &x.ident);
        let types = x.fields.iter().map(|x| self.payload_type(x));

        quote! {
            #[derive(Clone, Debug, PartialEq)]
            #(#attrs)*
            #vis enum #name #lifetime {
                #(#variants(#types),)*
            }

            impl #lifetime ::core::convert::TryFrom<#record #lifetime> for #name #lifetime {
                type Error = ::netlinker::Error;

                fn try_from(record: #record #lifetime) -> ::core::result::Result<Self, ::netlinker::Error> {
                    let present: [::core::option::Option<Self>; #count] = [#(record.#idents.map(Self::#variants)),*];
                    let mut present = ::core::iter::IntoIterator::into_iter(present).flatten();

                    match (present.next(), present.count()) {
                        (::core::option::Option::Some(x), 0) => ::core::result::Result::Ok(x),
                        (first, rest) => ::core::result::Result::Err(::netlinker::Error::OneOf {
                            set: #set,
                            present: usize::from(first.is_some()) + rest,
                        }),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Builder, Visibility, configure, spec::Spec};
    use insta::assert_snapshot;
    use test_case::test_case;

    const SPEC: &str = r"
name: relay
doc: A relay family.
attribute-sets:
  - name: route
    attributes:
      - { name: id, type: u32 }
      - { name: via, type: nest, nested-attributes: via }
  - name: via
    attributes:
      - { name: wire, type: nest, nested-attributes: wire }
      - { name: radio, type: nest, nested-attributes: radio }
  - name: wire
    attributes:
      - { name: port, type: u16 }
  - name: radio
    attributes:
      - { name: band, type: string }
operations:
  list:
    - name: get
      doc: Get.
      attribute-set: route
      do:
        reply:
          attributes: [id, via]
";

    fn optional() -> Builder {
        configure().optional("via.wire").optional("via.radio")
    }

    fn generate(builder: Builder, from: &str, to: &str) -> Result<String, String> {
        let spec: Spec = SPEC.replacen(from, to, 1).parse().unwrap();

        builder.generate(&spec).map_err(|e| e.to_string())
    }

    #[test]
    fn a_one_of_set_gives_an_enum_and_a_checked_conversion() {
        let x = generate(optional().one_of("via"), "", "").unwrap();

        let one_of = x.split("#[derive(").find(|x| x.contains("enum ViaOneOf"));

        assert_snapshot!(one_of.unwrap(), @r#"
        Clone, Debug, PartialEq)]
        pub enum ViaOneOf<'a> {
            Wire(Wire),
            Radio(Radio<'a>),
        }
        impl<'a> ::core::convert::TryFrom<Via<'a>> for ViaOneOf<'a> {
            type Error = ::netlinker::Error;
            fn try_from(record: Via<'a>) -> ::core::result::Result<Self, ::netlinker::Error> {
                let present: [::core::option::Option<Self>; 2] = [
                    record.wire.map(Self::Wire),
                    record.radio.map(Self::Radio),
                ];
                let mut present = ::core::iter::IntoIterator::into_iter(present).flatten();
                match (present.next(), present.count()) {
                    (::core::option::Option::Some(x), 0) => ::core::result::Result::Ok(x),
                    (first, rest) => {
                        ::core::result::Result::Err(::netlinker::Error::OneOf {
                            set: "via",
                            present: usize::from(first.is_some()) + rest,
                        })
                    }
                }
            }
        }
        "#);
    }

    #[test_case(optional().one_of("get"), "", "", "setting `get`: the path names no nested attribute set in the output" ; "an operation")]
    #[test_case(optional().one_of("route"), "", "", "setting `route`: the path names no nested attribute set in the output" ; "the set of an operation")]
    #[test_case(optional().one_of("via.wire"), "", "", "setting `via.wire`: this setting needs the path of an attribute set" ; "an attribute")]
    #[test_case(optional().one_of("."), "", "", "setting `.`: this setting needs the path of an attribute set" ; "the family")]
    #[test_case(configure().optional("via.wire").one_of("via"), "", "", "attribute `via.radio`: one_of on an attribute that is not optional is not supported" ; "a required attribute")]
    #[test_case(optional().one_of("via"), "{ name: port, type: u16 }", "{ name: port, type: u16 }\n      - { name: on, type: flag }", "ok" ; "a flag in another set")]
    #[test_case(optional().one_of("wire"), "{ name: port, type: u16 }", "{ name: on, type: flag }", "attribute `wire.on`: one_of on an attribute that is not optional is not supported" ; "a flag")]
    #[test_case(optional().one_of("wire"), "{ name: port, type: u16 }", "{ name: port, type: u16, multi-attr: true }", "attribute `wire.port`: one_of on an attribute that is not optional is not supported" ; "a multi attr")]
    #[test_case(optional().rename("via.radio", "wire_").one_of("via"), "", "", "`Wire` names two different things in the output" ; "two fields with one variant name")]
    #[test_case(optional().one_of("via"), "- name: get", "- name: via-one-of", "`ViaOneOf` names two different things in the output" ; "a record with the enum name")]
    fn a_one_of_that_has_no_enum_is_an_error(
        builder: Builder,
        from: &str,
        to: &str,
        message: &str,
    ) {
        assert_eq!(
            generate(builder, from, to).map_or_else(|e| e, |_| "ok".to_owned()),
            message
        );
    }

    #[test]
    fn the_enum_takes_the_visibility_and_the_type_attributes_of_its_record() {
        let x = generate(
            optional()
                .one_of("via")
                .visibility(Visibility::Crate)
                .type_attribute("via", "#[derive(Eq)]"),
            "",
            "",
        )
        .unwrap();

        assert!(x.contains("#[derive(Eq)]\npub(crate) enum ViaOneOf<'a> {"));
    }
}
