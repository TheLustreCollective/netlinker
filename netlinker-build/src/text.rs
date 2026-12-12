mod attrs;
mod book;
mod error;
mod header;
mod int;
mod kind;
mod layout;
mod message;
mod node;
mod render;
mod status;
#[cfg(test)]
mod tests;

pub use crate::text::error::{Error, Part, Place};
use crate::{
    resolve::Resolved,
    spec::{Extension, Spec},
    text::{
        book::Book,
        error::At,
        message::Codec,
        node::{Fields, Node},
    },
};
use netlinker::capture::{self, Direction};

const FORMAT: &str = "netlinker-capture";
const VERSION: i128 = 1;

const DEPTH: usize = 10;

const CONTROL: &str = include_str!("text/nlctrl.yaml");

fn control<X: Extension>(specs: &[Spec<X>]) -> Result<Option<Spec<X>>, Error> {
    if specs.iter().any(|x| x.name == "nlctrl") {
        return Ok(None);
    }

    CONTROL.parse().map(Some).map_err(|source| Error::Spec {
        family: "nlctrl".to_owned(),
        source,
    })
}

fn resolve<'s, X: Extension>(
    specs: &'s [Spec<X>],
    control: Option<&'s Spec<X>>,
) -> Result<Vec<Resolved<'s, X>>, Error> {
    specs
        .iter()
        .chain(control)
        .map(|x| {
            Resolved::new(x).map_err(|source| Error::Spec {
                family: x.name.clone(),
                source,
            })
        })
        .collect()
}

const fn direction_name(x: Direction) -> &'static str {
    match x {
        Direction::Sent => "sent",
        Direction::Received => "received",
    }
}

/// Bytes that a spec cannot name stay in hex, so that [`to_capture`] is exact.
pub fn to_text<X: Extension>(capture: &[u8], specs: &[Spec<X>]) -> Result<String, Error> {
    let control = control(specs)?;

    let specs = resolve(specs, control.as_ref())?;

    let mut entries = capture::entries(capture)?;

    let list = entries.by_ref().collect::<Result<Vec<_>, _>>()?;

    let book = Book::learn(&specs, &list);

    let mut top = vec![(Node::key(FORMAT), Node::Int(VERSION))];

    if book.port != 0 {
        top.push((Node::key("port"), Node::Int(book.port.into())));
    }

    if !book.table.is_empty() {
        let families = book
            .table
            .iter()
            .map(|(name, id)| (Node::key(name), Node::Int((*id).into())))
            .collect();

        top.push((Node::key("families"), Node::Map(families)));
    }

    let entries_node = list
        .iter()
        .map(|x| {
            let codec = Codec {
                book: &book,
                direction: x.direction,
            };

            Node::Map(vec![(
                Node::key(direction_name(x.direction)),
                codec.datagram(x.datagram),
            )])
        })
        .collect();

    top.push((Node::key("entries"), Node::List(entries_node)));

    if !entries.rest().is_empty() {
        top.push((Node::key("tail"), Node::hex(entries.rest())));
    }

    Ok(Node::Map(top).to_string())
}

fn header(node: &Node) -> Result<(), Error> {
    match node {
        Node::Map(xs) => match xs.first() {
            Some((Node::Str(k), Node::Int(VERSION))) if k == FORMAT => Ok(()),
            Some((Node::Str(k), v)) if k == FORMAT => Err(Error::Version {
                version: v.to_string(),
            }),
            _ => Err(Error::Header),
        },
        _ => Err(Error::Header),
    }
}

fn families(x: Option<&Node>, at: &At<'_>) -> Result<Vec<(String, u16)>, Error> {
    let at = at.key("families");

    x.map_or(Ok(&[][..]), |x| x.map(&at))?
        .iter()
        .map(|(k, v)| {
            let name = k.str(&at)?;

            Ok((name.to_owned(), v.number(&at.key(name), "a family id")?))
        })
        .collect()
}

fn options(text: &str) -> serde_saphyr::Options {
    let default = serde_saphyr::Budget::default();

    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_nodes: text.len().max(default.max_nodes),
            max_events: text.len().saturating_mul(2).max(default.max_events),
            max_total_scalar_bytes: text.len().max(default.max_total_scalar_bytes),
        },
    }
}

pub fn to_capture<X: Extension>(text: &str, specs: &[Spec<X>]) -> Result<Vec<u8>, Error> {
    let control = control(specs)?;

    let specs = resolve(specs, control.as_ref())?;

    let node: Node =
        serde_saphyr::from_str_with_options(text, options(text)).map_err(|e| Error::Parse {
            message: e.to_string(),
        })?;

    header(&node)?;

    let at = At::new(Part::Document);

    let mut fields = Fields::new(&node, &at)?;

    fields.take(FORMAT);

    let port = fields
        .take("port")
        .map_or(Ok(0), |x| x.number::<u32>(&at.key("port"), "u32"))?;

    let book = Book {
        table: families(fields.take("families"), &at)?,
        port,
        specs: &specs,
    };

    let mut buf = capture::HEAD.to_vec();

    let entries = fields
        .take("entries")
        .map_or(Ok(&[][..]), |x| x.list(&at.key("entries")))?;

    for (entry, x) in (1..).zip(entries) {
        let at = At::new(Part::Entry { entry });

        let (key, messages) = x.one(&at)?;

        let direction = match key {
            Node::Str(x) if x == "sent" => Direction::Sent,
            Node::Str(x) if x == "received" => Direction::Received,
            x => {
                return Err(Error::Unexpected {
                    at: at.place(),
                    key: x.to_string(),
                });
            }
        };

        let codec = Codec {
            book: &book,
            direction,
        };

        let mut datagram = vec![];

        for (message, x) in (1..).zip(messages.list(&at.key(direction_name(direction)))?) {
            codec.encode_padded(x, &At::new(Part::Message { entry, message }), &mut datagram)?;
        }

        buf.extend(capture::entry_head(direction, &datagram)?);
        buf.extend(datagram);
    }

    if let Some(x) = fields.take("tail") {
        buf.extend(x.bytes(&at.key("tail"))?);
    }

    fields.done(&at)?;

    Ok(buf)
}
