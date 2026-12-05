use crate::Error;
use genco::{
    fmt::{self, FmtWriter, Indentation},
    lang::{C, c},
};

pub(crate) const OPEN: &str = "/*";
pub(crate) const CLOSE: &str = "*/";
pub(crate) const TAB: &str = "\t";

fn directives_left(x: &str) -> String {
    x.split('\n')
        .map(|line| match line.trim_start_matches('\t') {
            directive if directive.starts_with('#') => directive,
            _ => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn print(x: &c::Tokens) -> Result<String, Error> {
    let config = fmt::Config::from_lang::<C>().with_indentation(Indentation::Tab);

    let mut out = FmtWriter::new(String::new());

    x.format_file(&mut out.as_formatter(&config), &c::Config::default())?;

    Ok(directives_left(&out.into_inner()))
}

#[cfg(test)]
mod tests {
    use crate::print::directives_left;

    #[test]
    fn a_directive_in_a_block_moves_to_the_first_column() {
        assert_eq!(
            directives_left("{\n\t\t#ifdef A\n\t\t.a = 1,\n\t\t#endif\n}\n"),
            "{\n#ifdef A\n\t\t.a = 1,\n#endif\n}\n"
        );
    }
}
