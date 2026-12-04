use crate::Error;
use proc_macro2::Ident;

fn ident(x: &str) -> Result<Ident, Error> {
    syn::parse_str::<Ident>(x)
        .or_else(|_| syn::parse_str::<Ident>(&format!("r#{x}")))
        .map_err(|_| Error::Ident { name: x.to_owned() })
}

fn words(x: &str) -> impl Iterator<Item = &str> {
    x.split(['-', '_']).filter(|x| !x.is_empty())
}

pub(crate) fn pascal(x: &str) -> Result<Ident, Error> {
    let name: String = words(x)
        .flat_map(|x| {
            let mut cs = x.chars();

            cs.next().into_iter().flat_map(char::to_uppercase).chain(cs)
        })
        .collect();

    ident(&name)
}

pub(crate) fn snake(x: &str) -> Result<Ident, Error> {
    ident(&words(x).collect::<Vec<_>>().join("_").to_lowercase())
}

#[cfg(test)]
mod tests {
    use crate::generate::names::{pascal, snake};
    use test_case::test_case;

    #[test_case("memused-max", "MemusedMax", "memused_max")]
    #[test_case("__lustre-attr-max", "LustreAttrMax", "lustre_attr_max")]
    #[test_case("type", "Type", "r#type")]
    #[test_case("ipv4", "Ipv4", "ipv4")]
    fn a_name_becomes_an_identifier(x: &str, types: &str, fields: &str) {
        assert_eq!(pascal(x).unwrap().to_string(), types);
        assert_eq!(snake(x).unwrap().to_string(), fields);
    }

    #[test]
    fn a_name_that_cannot_be_an_identifier_is_an_error() {
        assert!(pascal("802-1x").is_err());
        assert!(snake("self").is_err());
    }
}
