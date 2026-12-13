use crate::{
    spec::Extension,
    text::{
        attrs::{ExtAck, align, list},
        error::{At, Error},
        header::{ACK_TLVS, CAPPED, HEADER, Header, flag_bits, head_keys},
        message::{Codec, FIRST_FAMILY},
        node::{Fields, Node},
    },
};
use netlinker::capture::Direction;

const STATUS: usize = 4;

impl<'a, X: Extension + 'a> Codec<'a, X> {
    const fn request(&self) -> Self {
        Self {
            book: self.book,
            direction: Direction::Sent,
        }
    }

    pub(crate) fn error(&self, h: &Header, body: &[u8]) -> Option<Node> {
        let (status, rest) = body.split_first_chunk::<STATUS>()?;

        let mut map = vec![(
            Node::key("error"),
            Node::Int(i32::from_ne_bytes(*status).into()),
        )];

        head_keys(&mut map, h, self.port());

        let request = self.request();

        let echo = match h.flags & CAPPED {
            0 => {
                let (head, _) = rest.split_first_chunk::<HEADER>()?;
                let len = usize::try_from(Header::parse(head).len).ok()?;
                let echo = rest.get(..len)?;

                map.push((Node::key("request"), request.message(echo)));

                len
            }
            _ => {
                let (head, _) = rest.split_first_chunk::<HEADER>()?;

                map.push((Node::key("request"), request.capped(&Header::parse(head))));

                HEADER
            }
        };

        let after = rest.get(echo..)?;

        self.ext_ack(map, h.flags, STATUS + echo, after)
    }

    pub(crate) fn done(&self, h: &Header, body: &[u8]) -> Option<Node> {
        let (status, rest) = body.split_first_chunk::<STATUS>()?;

        let mut map = vec![(
            Node::key("done"),
            Node::Int(i32::from_ne_bytes(*status).into()),
        )];

        head_keys(&mut map, h, self.port());

        self.ext_ack(map, h.flags, STATUS, rest)
    }

    fn ext_ack(
        &self,
        mut map: Vec<(Node, Node)>,
        flags: u16,
        used: usize,
        after: &[u8],
    ) -> Option<Node> {
        match flags & ACK_TLVS {
            0 => after.is_empty().then_some(Node::Map(map)),
            _ => {
                let tlvs = after.get(align(used) - used..)?;

                map.push((Node::key("ext-ack"), list::<X>(&ExtAck, tlvs, 0)));

                Some(Node::Map(map))
            }
        }
    }

    fn capped(&self, h: &Header) -> Node {
        let first = match h.kind {
            kind if kind >= FIRST_FAMILY => (Node::key("family"), self.family_key(kind)),
            kind => (Node::key("type"), Node::Int(kind.into())),
        };

        let mut map = vec![(Node::key("length"), Node::Int(h.len.into())), first];

        head_keys(&mut map, h, self.port());

        Node::Map(map)
    }

    pub(crate) fn encode_echo(
        &self,
        x: &Node,
        at: &At<'_>,
        buf: &mut Vec<u8>,
    ) -> Result<(), Error> {
        let request = self.request();

        let Node::Map(_) = x else {
            return request.encode(x, at, buf);
        };

        let mut fields = Fields::new(x, at)?;

        let Some(len) = fields.take("length") else {
            return request.encode(x, at, buf);
        };

        let len = len.number::<u32>(&at.key("length"), "u32")?;

        let (_, kind) = request.kind(&mut fields, at)?;

        let flags = flag_bits(kind, fields.take("flags"), at)?;
        let seq = fields
            .need("seq", at)?
            .number::<u32>(&at.key("seq"), "u32")?;

        let port = fields.take("port").map_or(Ok(request.port()), |x| {
            x.number::<u32>(&at.key("port"), "u32")
        })?;

        fields.done(at)?;

        Header {
            len,
            kind,
            flags,
            seq,
            port,
        }
        .write(buf);

        Ok(())
    }
}
