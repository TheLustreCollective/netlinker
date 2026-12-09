use crate::family::Mode;
use std::fmt;

#[derive(Clone, Debug)]
pub(crate) enum Place {
    Spec,
    Path(String),
    Family(String),
    Definition(String),
    Entry(String, String),
    Set(String),
    Attribute(String, String),
    Operations,
    Operation(String),
    Handler(Mode, String),
    Request(Mode, String),
    Call(Mode, String),
    Hook(Mode, &'static str, String),
    Group(String),
    Max(Box<Self>),
    Count(Box<Self>),
    Policy(Box<Self>),
    Reader(Box<Self>),
    UapiGuard(String),
    PolicyGuard,
    FamilyGuard,
    UserGuard,
    ReplyGuard,
    Presence(String),
    Kind(String),
    Values(String),
    Record,
    Table,
    Setting(&'static str),
}

// slopguard-disable-next-line no-manual-display -- most variants format their fields into the text
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spec => f.write_str("the spec"),
            Self::Path(x) => f.write_str(x),
            Self::Family(x) => write!(f, "the family `{x}`"),
            Self::Definition(x) => write!(f, "definition `{x}`"),
            Self::Entry(definition, x) => write!(f, "entry `{definition}.{x}`"),
            Self::Set(x) => write!(f, "attribute set `{x}`"),
            Self::Attribute(set, x) => write!(f, "attribute `{set}.{x}`"),
            Self::Operations => f.write_str("the operations"),
            Self::Operation(x) => write!(f, "operation `{x}`"),
            Self::Handler(mode, x) => write!(f, "the `{mode}` handler of operation `{x}`"),
            Self::Request(mode, x) => write!(f, "the `{mode}` request of operation `{x}`"),
            Self::Call(mode, x) => write!(f, "the `{mode}` call of operation `{x}`"),
            Self::Hook(mode, key, x) => write!(f, "the `{mode}.{key}` of operation `{x}`"),
            Self::Group(x) => write!(f, "multicast group `{x}`"),
            Self::Max(x) => write!(f, "the max of {x}"),
            Self::Count(x) => write!(f, "the count of {x}"),
            Self::Policy(x) => write!(f, "the policy of {x}"),
            Self::Reader(x) => write!(f, "the request reader of {x}"),
            Self::UapiGuard(x) => write!(f, "the include guard of `{x}`"),
            Self::PolicyGuard => f.write_str("the include guard of the policy header"),
            Self::FamilyGuard => f.write_str("the include guard of the family header"),
            Self::UserGuard => f.write_str("the include guard of the user header"),
            Self::ReplyGuard => f.write_str("the include guard of the reply header"),
            Self::Presence(x) => write!(f, "the presence bits of attribute set `{x}`"),
            Self::Kind(x) => write!(f, "the variant kind of attribute set `{x}`"),
            Self::Values(x) => write!(f, "the values functions of attribute set `{x}`"),
            Self::Record => f.write_str("the family record"),
            Self::Table => f.write_str("the operation table"),
            Self::Setting(x) => write!(f, "the {x} guard"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Place;
    use crate::family::Mode;
    use test_case::test_case;

    #[test_case(Place::Call(Mode::Dump, "get".to_owned()), "the `dump` call of operation `get`"; "a call")]
    #[test_case(Place::Reader(Box::new(Place::Set("peer".to_owned()))), "the request reader of attribute set `peer`"; "a reader")]
    #[test_case(Place::UapiGuard("tiny.h".to_owned()), "the include guard of `tiny.h`"; "the uapi guard")]
    #[test_case(Place::PolicyGuard, "the include guard of the policy header"; "the policy guard")]
    #[test_case(Place::FamilyGuard, "the include guard of the family header"; "the family guard")]
    #[test_case(Place::UserGuard, "the include guard of the user header"; "the user guard")]
    #[test_case(Place::ReplyGuard, "the include guard of the reply header"; "the reply guard")]
    fn a_place_names_itself(place: Place, text: &str) {
        assert_eq!(place.to_string(), text);
    }
}
