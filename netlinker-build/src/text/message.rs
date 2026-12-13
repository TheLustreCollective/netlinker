use crate::{
    resolve::{Op, Resolved},
    spec::Extension,
    text::{
        attrs::{ExtAck, Keys, Named, Unnamed, align, list},
        book::Book,
        error::{At, Error, Part},
        header::{DONE, ERROR, HEADER, Header, flag_bits, head_keys},
        layout::{Layout, layout},
        node::{Fields, Node},
    },
};
use netlinker::capture::Direction;

pub(crate) const GENL: usize = 4;

pub(crate) const FIRST_FAMILY: u16 = 16;

fn number<X: Extension>(op: &Op<'_, X>, direction: Direction) -> Option<u16> {
    match direction {
        Direction::Sent => op.request,
        Direction::Received => op.reply,
    }
}

fn operation<'a, X: Extension + 'a>(
    r: &'a Resolved<'a, X>,
    command: u8,
    direction: Direction,
) -> Option<&'a Op<'a, X>> {
    r.operations()
        .find(|x| number(x, direction) == Some(command.into()))
}

struct Family<'a, X: Extension + 'a> {
    name: Option<&'a str>,
    spec: Option<&'a Resolved<'a, X>>,
}

impl<'a, X: Extension + 'a> Family<'a, X> {
    fn version(&self) -> u8 {
        self.spec.and_then(|x| x.spec.version).unwrap_or(1)
    }

    fn header(&self, op: Option<&Op<'a, X>>) -> Option<Option<Layout<'a>>> {
        let Some(r) = self.spec else {
            return Some(None);
        };

        match op.and_then(|x| x.spec.fixed_header.as_ref()).or(r
            .spec
            .operations
            .fixed_header
            .as_ref())
        {
            None => Some(None),
            Some(name) => layout(r, name, 0).map(Some),
        }
    }

    fn keys(&self, op: Option<&Op<'a, X>>, unnamed: &'a Unnamed<'a>) -> Box<dyn Keys<'a, X> + 'a> {
        let named = self.spec.zip(op).and_then(|(r, op)| {
            op.spec
                .attribute_set
                .as_ref()
                .and_then(|x| r.set(x))
                .map(|set| Named::new(r, set))
        });

        match named {
            Some(x) => Box::new(x),
            None => Box::new(Unnamed {
                family: unnamed.family,
            }),
        }
    }
}

pub(crate) struct Codec<'a, X: Extension + 'a> {
    pub(crate) book: &'a Book<'a, X>,
    pub(crate) direction: Direction,
}

impl<'a, X: Extension + 'a> Codec<'a, X> {
    pub(crate) const fn port(&self) -> u32 {
        match self.direction {
            Direction::Sent => 0,
            Direction::Received => self.book.port,
        }
    }

    fn family(&self, id: u16) -> Family<'a, X> {
        let name = self.book.name(id);

        Family {
            name,
            spec: name.and_then(|x| self.book.spec(x)),
        }
    }

    pub(crate) fn family_key(&self, id: u16) -> Node {
        self.book.name(id).map_or(Node::Int(id.into()), Node::key)
    }

    pub(crate) fn datagram(&self, xs: &[u8]) -> Node {
        let mut items = vec![];
        let mut rest = xs;

        while let Some((head, _)) = rest.split_first_chunk::<HEADER>() {
            let len = usize::try_from(Header::parse(head).len).unwrap_or(usize::MAX);

            let Some(message) = rest.get(..len).filter(|_| len >= HEADER) else {
                break;
            };

            let (unit, next) = rest.split_at(align(len).min(rest.len()));

            let x = self.message(message);

            let mut buf = vec![];

            let exact = self
                .encode_padded(&x, &At::new(Part::Document), &mut buf)
                .is_ok()
                && buf == unit;

            items.push(if exact { x } else { Node::hex(unit) });

            rest = next;
        }

        if !rest.is_empty() {
            items.push(Node::hex(rest));
        }

        Node::List(items)
    }

    fn exact(&self, x: Node, xs: &[u8]) -> Option<Node> {
        let mut buf = vec![];

        (self.encode(&x, &At::new(Part::Document), &mut buf).is_ok() && buf == xs).then_some(x)
    }

    pub(crate) fn message(&self, xs: &[u8]) -> Node {
        let Some((head, body)) = xs.split_first_chunk::<HEADER>() else {
            return Node::hex(xs);
        };

        let h = Header::parse(head);

        let named = match h.kind {
            ERROR => self.error(&h, body),
            DONE => self.done(&h, body),
            kind if kind >= FIRST_FAMILY => self.generic(&h, body),
            _ => None,
        };

        named.and_then(|x| self.exact(x, xs)).unwrap_or_else(|| {
            let first = match h.kind {
                kind if kind >= FIRST_FAMILY => (Node::key("family"), self.family_key(kind)),
                kind => (Node::key("type"), Node::Int(kind.into())),
            };

            let mut map = vec![first];

            head_keys(&mut map, &h, self.port());

            if !body.is_empty() {
                map.push((Node::key("payload"), Node::hex(body)));
            }

            Node::Map(map)
        })
    }

    fn generic(&self, h: &Header, body: &[u8]) -> Option<Node> {
        let ([command, version, 0, 0], rest) = body.split_first_chunk::<GENL>()? else {
            return None;
        };

        let family = self.family(h.kind);
        let op = family
            .spec
            .and_then(|r| operation(r, *command, self.direction));

        let mut map = vec![
            (Node::key("family"), self.family_key(h.kind)),
            (
                Node::key("command"),
                op.map_or(Node::Int((*command).into()), |x| Node::key(&x.spec.name)),
            ),
        ];

        if *version != family.version() {
            map.push((Node::key("version"), Node::Int((*version).into())));
        }

        head_keys(&mut map, h, self.port());

        let rest = match family.header(op)? {
            None => rest,
            Some(x) => {
                let (fixed, rest) = rest.split_at_checked(x.size())?;

                map.push((Node::key("header"), x.decode(fixed)?));

                rest
            }
        };

        let unnamed = Unnamed {
            family: family.name.unwrap_or_default(),
        };

        if !rest.is_empty() {
            map.push((
                Node::key("attributes"),
                list(family.keys(op, &unnamed).as_ref(), rest, 0),
            ));
        }

        Some(Node::Map(map))
    }

    pub(crate) fn encode_padded(
        &self,
        x: &Node,
        at: &At<'_>,
        buf: &mut Vec<u8>,
    ) -> Result<(), Error> {
        if let Node::Str(_) = x {
            buf.extend(x.bytes(at)?);

            return Ok(());
        }

        self.encode(x, at, buf)?;

        buf.resize(align(buf.len()), 0);

        Ok(())
    }

    pub(crate) fn kind(&self, fields: &mut Fields<'_>, at: &At<'_>) -> Result<(Form, u16), Error> {
        let keys = ["family", "error", "done", "type"].map(|x| fields.take(x));

        match keys {
            [Some(x), None, None, None] => {
                let at = at.key("family");

                let id = match x {
                    Node::Str(name) => self.book.id(name).ok_or_else(|| Error::UnknownFamily {
                        at: at.place(),
                        name: name.clone(),
                    })?,
                    x => x.number(&at, "a family id")?,
                };

                Ok((Form::Family, id))
            }
            [None, Some(x), None, None] => Ok((
                Form::Status(x.number(&at.key("error"), "an error code")?),
                ERROR,
            )),
            [None, None, Some(x), None] => {
                Ok((Form::Status(x.number(&at.key("done"), "a status")?), DONE))
            }
            [None, None, None, Some(x)] => {
                Ok((Form::Type, x.number(&at.key("type"), "a message type")?))
            }
            _ => Err(Error::Missing {
                at: at.place(),
                key: "one of family, error, done and type".to_owned(),
            }),
        }
    }

    pub(crate) fn encode(&self, x: &Node, at: &At<'_>, buf: &mut Vec<u8>) -> Result<(), Error> {
        if let Node::Str(_) = x {
            buf.extend(x.bytes(at)?);

            return Ok(());
        }

        let mut fields = Fields::new(x, at)?;

        let (kind, id) = self.kind(&mut fields, at)?;

        let flags = flag_bits(id, fields.take("flags"), at)?;
        let seq = fields
            .need("seq", at)?
            .number::<u32>(&at.key("seq"), "u32")?;

        let port = fields
            .take("port")
            .map_or(Ok(self.port()), |x| x.number::<u32>(&at.key("port"), "u32"))?;

        let mut body = vec![];

        match (kind, fields.take("payload")) {
            (Form::Type, payload) | (Form::Family, payload @ Some(_)) => {
                if let Some(x) = payload {
                    body.extend(x.bytes(&at.key("payload"))?);
                }
            }
            (Form::Family, None) => self.encode_generic(id, &mut fields, at, &mut body)?,
            (Form::Status(code), None) => {
                body.extend(code.to_ne_bytes());

                if id == ERROR {
                    self.encode_echo(fields.need("request", at)?, &at.key("request"), &mut body)?;
                }

                if let Some(x) = fields.take("ext-ack") {
                    body.resize(align(body.len()), 0);

                    Keys::<X>::encode_list(&ExtAck, x, &at.key("ext-ack"), &mut body)?;
                }
            }
            (Form::Status(_), Some(_)) => {
                return Err(Error::Unexpected {
                    at: at.place(),
                    key: "payload".to_owned(),
                });
            }
        }

        fields.done(at)?;

        let len = HEADER + body.len();

        Header {
            len: u32::try_from(len).map_err(|_| at.too_long(len, usize::MAX))?,
            kind: id,
            flags,
            seq,
            port,
        }
        .write(buf);

        buf.extend(body);

        Ok(())
    }

    fn encode_generic(
        &self,
        id: u16,
        fields: &mut Fields<'_>,
        at: &At<'_>,
        buf: &mut Vec<u8>,
    ) -> Result<(), Error> {
        let family = self.family(id);

        let command_at = at.key("command");

        let command = match fields.need("command", at)? {
            Node::Str(name) => {
                let r = family.spec.ok_or_else(|| Error::NoSpec {
                    at: command_at.place(),
                    family: family.name.map_or_else(|| id.to_string(), str::to_owned),
                    name: name.clone(),
                })?;

                r.operation(name)
                    .and_then(|x| number(x, self.direction))
                    .and_then(|x| u8::try_from(x).ok())
                    .ok_or_else(|| Error::UnknownOperation {
                        at: command_at.place(),
                        family: r.spec.name.clone(),
                        name: name.clone(),
                    })?
            }
            x => x.number::<u8>(&command_at, "u8")?,
        };

        let op = family
            .spec
            .and_then(|r| operation(r, command, self.direction));

        let version = fields.take("version").map_or(Ok(family.version()), |x| {
            x.number::<u8>(&at.key("version"), "u8")
        })?;

        buf.extend([command, version, 0, 0]);

        match (family.header(op), fields.take("header")) {
            (Some(Some(x)), Some(node)) => x.encode(node, &at.key("header"), buf)?,
            (_, None) => {}
            (Some(None) | None, Some(_)) => {
                return Err(Error::Unexpected {
                    at: at.place(),
                    key: "header".to_owned(),
                });
            }
        }

        let unnamed = Unnamed {
            family: family.name.unwrap_or_default(),
        };

        if let Some(x) = fields.take("attributes") {
            family
                .keys(op, &unnamed)
                .encode_list(x, &at.key("attributes"), buf)?;
        }

        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Form {
    Family,
    Status(i32),
    Type,
}
