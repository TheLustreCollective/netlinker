use netlinker_c::{Builder, Error, Output, Source};

pub(crate) fn generate(
    builder: &Builder,
    name: &str,
    text: &str,
    x: Output,
) -> Result<String, Error> {
    builder.generate(&Source::parse(name, text)?, x)
}
