use crate::{
    Fault,
    attrs::{ATTR_HEADER, align},
};

const NESTED: u16 = 0x8000;

fn header(len: usize, kind: u16) -> Result<[u8; ATTR_HEADER], Fault> {
    let [l0, l1] = u16::try_from(len)
        .map_err(|_| Fault::TooLong { len })?
        .to_ne_bytes();

    let [t0, t1] = kind.to_ne_bytes();

    Ok([l0, l1, t0, t1])
}

fn pad(buf: &mut Vec<u8>) {
    buf.resize(align(buf.len()), 0);
}

#[inline]
pub fn put(buf: &mut Vec<u8>, kind: u16, payload: &[u8]) -> Result<(), Fault> {
    buf.extend_from_slice(&header(payload.len() + ATTR_HEADER, kind)?);
    buf.extend_from_slice(payload);
    pad(buf);

    Ok(())
}

pub fn put_str(buf: &mut Vec<u8>, kind: u16, x: &str) -> Result<(), Fault> {
    if let Some(at) = x.bytes().position(|x| x == 0) {
        return Err(Fault::Nul { at });
    }

    buf.extend_from_slice(&header(x.len() + ATTR_HEADER + 1, kind)?);
    buf.extend_from_slice(x.as_bytes());
    buf.push(0);
    pad(buf);

    Ok(())
}

pub fn put_uint(buf: &mut Vec<u8>, kind: u16, x: u64) -> Result<(), Fault> {
    match u32::try_from(x) {
        Ok(x) => put(buf, kind, &x.to_ne_bytes()),
        Err(_) => put(buf, kind, &x.to_ne_bytes()),
    }
}

pub fn put_sint(buf: &mut Vec<u8>, kind: u16, x: i64) -> Result<(), Fault> {
    match i32::try_from(x) {
        Ok(x) => put(buf, kind, &x.to_ne_bytes()),
        Err(_) => put(buf, kind, &x.to_ne_bytes()),
    }
}

#[must_use]
pub struct Nest {
    start: usize,
    kind: u16,
}

impl Nest {
    pub fn begin(buf: &mut Vec<u8>, kind: u16) -> Self {
        let start = buf.len();

        buf.extend_from_slice(&[0; ATTR_HEADER]);

        Self { start, kind }
    }

    pub fn end(self, buf: &mut [u8]) -> Result<(), Fault> {
        let x = header(buf.len() - self.start, self.kind | NESTED)?;
        let have = buf.len();

        buf.get_mut(self.start..self.start + ATTR_HEADER)
            .ok_or(Fault::Length {
                need: self.start + ATTR_HEADER,
                have,
            })?
            .copy_from_slice(&x);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Fault, Nest, put, put_sint, put_str, put_uint};

    #[test]
    fn put_pads_to_4_bytes() {
        let mut buf = vec![];

        put(&mut buf, 2, &[9]).unwrap();

        assert_eq!(buf, [5, 0, 2, 0, 9, 0, 0, 0]);
    }

    #[test]
    fn put_str_ends_the_string_with_a_nul() {
        let mut buf = vec![];

        put_str(&mut buf, 1, "abcd").unwrap();

        assert_eq!(buf, [9, 0, 1, 0, b'a', b'b', b'c', b'd', 0, 0, 0, 0]);
    }

    #[test]
    fn put_str_refuses_a_zero_byte_inside_the_string() {
        let mut buf = vec![];

        assert_eq!(put_str(&mut buf, 1, "ab\0c"), Err(Fault::Nul { at: 2 }));
    }

    #[test]
    fn uint_and_sint_take_4_bytes_when_the_value_fits() {
        let mut buf = vec![];

        put_uint(&mut buf, 1, 7).unwrap();
        put_sint(&mut buf, 1, i64::MIN).unwrap();

        assert_eq!(buf.len(), 8 + 12);
    }

    #[test]
    fn a_nest_has_the_nested_bit_and_the_length_of_its_body() {
        let mut buf = vec![1, 2, 3, 4];

        let x = Nest::begin(&mut buf, 3);

        put(&mut buf, 1, &[9]).unwrap();

        x.end(&mut buf).unwrap();

        assert_eq!(buf, [1, 2, 3, 4, 12, 0, 3, 0x80, 5, 0, 1, 0, 9, 0, 0, 0]);
    }

    #[test]
    fn a_payload_past_16_bits_is_refused() {
        let mut buf = vec![];

        assert_eq!(
            put(&mut buf, 1, &[0; 65_532]),
            Err(Fault::TooLong { len: 65_536 })
        );
    }
}
