use crate::{
    resolve::Resolved,
    spec::Extension,
    text::{header::messages, message::GENL},
};
use netlinker::{
    Attrs,
    capture::{Direction, Entry},
};

const CTRL: u16 = 16;
const CTRL_FAMILY_ID: u16 = 1;
const CTRL_FAMILY_NAME: u16 = 2;

pub(crate) struct Book<'a, X: Extension + 'a> {
    pub(crate) table: Vec<(String, u16)>,
    pub(crate) port: u32,
    pub(crate) specs: &'a [Resolved<'a, X>],
}

impl<'a, X: Extension + 'a> Book<'a, X> {
    pub(crate) fn learn(specs: &'a [Resolved<'a, X>], entries: &[Entry<'_>]) -> Self {
        let mut table: Vec<(String, u16)> = vec![];
        let mut asked: Vec<(u32, String)> = vec![];

        let mut add = |name: &str, id: u16| {
            if !table.iter().any(|(x, _)| x == name) {
                table.push((name.to_owned(), id));
            }
        };

        for x in entries {
            for (h, body) in messages(x.datagram).filter(|(h, _)| h.kind == CTRL) {
                add("nlctrl", CTRL);

                let (id, name) = ctrl(body.get(GENL..).unwrap_or_default());

                match (x.direction, id, name) {
                    (Direction::Sent, _, Some(name)) => asked.push((h.seq, name.to_owned())),
                    (Direction::Received, Some(id), Some(name)) => add(name, id),
                    (Direction::Received, Some(id), None) => {
                        if let Some((_, name)) = asked.iter().rev().find(|(seq, _)| *seq == h.seq) {
                            add(name, id);
                        }
                    }
                    _ => {}
                }
            }
        }

        Self {
            table,
            port: port(entries),
            specs,
        }
    }

    pub(crate) fn name(&self, id: u16) -> Option<&str> {
        self.table
            .iter()
            .find(|(_, x)| *x == id)
            .map(|(x, _)| x.as_str())
    }

    pub(crate) fn id(&self, name: &str) -> Option<u16> {
        self.table.iter().find(|(x, _)| x == name).map(|(_, x)| *x)
    }

    pub(crate) fn spec(&self, name: &str) -> Option<&'a Resolved<'a, X>> {
        self.specs.iter().find(|x| x.spec.name == name)
    }
}

fn port(entries: &[Entry<'_>]) -> u32 {
    let mut counts: Vec<(u32, usize)> = vec![];

    for x in entries
        .iter()
        .filter(|x| x.direction == Direction::Received)
    {
        for (h, _) in messages(x.datagram) {
            match counts.iter_mut().find(|(port, _)| *port == h.port) {
                Some((_, n)) => *n += 1,
                None => counts.push((h.port, 1)),
            }
        }
    }

    counts
        .iter()
        .rev()
        .max_by_key(|(_, n)| *n)
        .map_or(0, |(port, _)| *port)
}

fn ctrl(xs: &[u8]) -> (Option<u16>, Option<&str>) {
    Attrs::new("nlctrl", xs)
        .map_while(Result::ok)
        .fold((None, None), |(id, name), x| match x.kind() {
            CTRL_FAMILY_ID => (x.u16().ok().or(id), name),
            CTRL_FAMILY_NAME => (id, x.str().ok().or(name)),
            _ => (id, name),
        })
}
