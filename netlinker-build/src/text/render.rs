use crate::text::node::Node;
use core::fmt::{self, Write as _};

// slopguard-disable-next-line no-manual-display -- most variants format their fields into the text
impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("~"),
            Self::Bool(x) => write!(f, "{x}"),
            Self::Int(x) => write!(f, "{x}"),
            Self::Str(x) => string(x, f),
            Self::List(xs) => {
                f.write_str("[")?;

                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }

                    write!(f, "{x}")?;
                }

                f.write_str("]")
            }
            Self::Map(xs) => match xs.as_slice() {
                [] => f.write_str("{}"),
                _ => Block(self, 0).write(f),
            },
        }
    }
}

const KEYWORDS: [&str; 9] = ["y", "n", "yes", "no", "on", "off", "true", "false", "null"];

fn plain(x: &str) -> bool {
    x.chars()
        .next()
        .is_some_and(|x| x.is_ascii_alphabetic() || x == '_')
        && x.chars()
            .all(|x| x.is_ascii_alphanumeric() || matches!(x, '_' | '-' | '.'))
        && !KEYWORDS.contains(&x.to_ascii_lowercase().as_str())
}

fn printable(x: char) -> bool {
    matches!(u32::from(x), 0x20..=0x7e | 0xa0..=0xd7ff | 0xe000..=0xfffd | 0x1_0000..)
        && !matches!(x, '\u{feff}' | '\u{2028}' | '\u{2029}')
}

fn string(x: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if plain(x) {
        return f.write_str(x);
    }

    f.write_char('"')?;

    for c in x.chars() {
        match (c, u32::from(c)) {
            ('"' | '\\', _) => write!(f, "\\{c}"),
            (c, _) if printable(c) => f.write_char(c),
            (_, n @ ..=0xff) => write!(f, "\\x{n:02x}"),
            (_, n @ ..=0xffff) => write!(f, "\\u{n:04x}"),
            (_, n) => write!(f, "\\U{n:08x}"),
        }?;
    }

    f.write_char('"')
}

fn inline(x: &Node) -> bool {
    match x {
        Node::List(xs) => xs
            .iter()
            .all(|x| !matches!(x, Node::List(_) | Node::Map(_))),
        Node::Map(xs) => xs.is_empty(),
        Node::Null | Node::Bool(_) | Node::Int(_) | Node::Str(_) => true,
    }
}

#[derive(Clone, Copy)]
struct Block<'a>(&'a Node, usize);

impl Block<'_> {
    fn entries(
        xs: &[(Node, Node)],
        indent: usize,
        inline_first: bool,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        for (i, (k, v)) in xs.iter().enumerate() {
            if i > 0 || !inline_first {
                write!(f, "{:indent$}", "")?;
            }

            write!(f, "{k}:")?;

            Self::after(v, indent, f)?;
        }

        Ok(())
    }

    fn after(x: &Node, indent: usize, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match x {
            x if inline(x) => writeln!(f, " {x}"),
            x => {
                writeln!(f)?;

                Block(x, indent + 2).write(f)
            }
        }
    }

    fn items(xs: &[Node], indent: usize, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for x in xs {
            write!(f, "{:indent$}-", "")?;

            match x {
                x if inline(x) => writeln!(f, " {x}"),
                Node::Map(ys) => {
                    f.write_str(" ")?;

                    Self::entries(ys, indent + 2, true, f)
                }
                x => {
                    writeln!(f)?;

                    Block(x, indent + 2).write(f)
                }
            }?;
        }

        Ok(())
    }
}

impl Block<'_> {
    fn write(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(x, indent) = self;

        match x {
            Node::Map(xs) => Self::entries(xs, indent, false, f),
            Node::List(xs) => Self::items(xs, indent, f),
            x => writeln!(f, "{:indent$}{x}", ""),
        }
    }
}
