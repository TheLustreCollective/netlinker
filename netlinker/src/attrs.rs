use crate::{Error, Fault};

pub(crate) const ATTR_HEADER: usize = 4;
const ALIGN: usize = 4;
const TYPE_MASK: u16 = 0x3fff;

pub(crate) const fn align(len: usize) -> usize {
    (len + ALIGN - 1) & !(ALIGN - 1)
}

#[derive(Clone, Debug)]
pub struct Attrs<'a> {
    set: &'static str,
    rest: &'a [u8],
}

impl<'a> Attrs<'a> {
    pub const fn new(set: &'static str, payload: &'a [u8]) -> Self {
        Self { set, rest: payload }
    }

    fn split(&self) -> Result<(Attr<'a>, &'a [u8]), Error> {
        let truncated = |need| Error::Truncated {
            set: self.set,
            need,
            have: self.rest.len(),
        };

        let ([l0, l1, t0, t1], _) = self
            .rest
            .split_first_chunk::<ATTR_HEADER>()
            .ok_or(truncated(ATTR_HEADER))?;

        let len = usize::from(u16::from_ne_bytes([*l0, *l1]));

        let payload = self
            .rest
            .get(ATTR_HEADER..len.max(ATTR_HEADER))
            .ok_or(truncated(len.max(ATTR_HEADER)))?;

        if len < ATTR_HEADER {
            return Err(truncated(ATTR_HEADER));
        }

        Ok((
            Attr {
                kind: u16::from_ne_bytes([*t0, *t1]) & TYPE_MASK,
                payload,
            },
            self.after_unpadded_last(len),
        ))
    }

    fn after_unpadded_last(&self, len: usize) -> &'a [u8] {
        self.rest.get(align(len)..).unwrap_or_default()
    }
}

impl<'a> Iterator for Attrs<'a> {
    type Item = Result<Attr<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }

        match self.split() {
            Ok((x, rest)) => {
                self.rest = rest;

                Some(Ok(x))
            }
            Err(e) => {
                self.rest = &[];

                Some(Err(e))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attr<'a> {
    kind: u16,
    payload: &'a [u8],
}

macro_rules! readers {
    ($($name:ident: $ty:ty = $from:ident;)*) => {
        $(
            pub fn $name(&self) -> Result<$ty, Fault> {
                self.array().map(<$ty>::$from)
            }
        )*
    };
}

impl<'a> Attr<'a> {
    pub const fn kind(&self) -> u16 {
        self.kind
    }

    pub const fn bytes(&self) -> &'a [u8] {
        self.payload
    }

    pub const fn nested(&self, set: &'static str) -> Attrs<'a> {
        Attrs::new(set, self.payload)
    }

    fn array<const N: usize>(&self) -> Result<[u8; N], Fault> {
        <[u8; N]>::try_from(self.payload).map_err(|_| Fault::Length {
            need: N,
            have: self.payload.len(),
        })
    }

    readers! {
        u8: u8 = from_ne_bytes;
        u16: u16 = from_ne_bytes;
        u32: u32 = from_ne_bytes;
        u64: u64 = from_ne_bytes;
        i8: i8 = from_ne_bytes;
        i16: i16 = from_ne_bytes;
        i32: i32 = from_ne_bytes;
        i64: i64 = from_ne_bytes;
        u16_be: u16 = from_be_bytes;
        u32_be: u32 = from_be_bytes;
        u64_be: u64 = from_be_bytes;
        i16_be: i16 = from_be_bytes;
        i32_be: i32 = from_be_bytes;
        i64_be: i64 = from_be_bytes;
    }

    pub fn uint(&self) -> Result<u64, Fault> {
        match self.payload.len() {
            4 => self.u32().map(u64::from),
            _ => self.u64().map_err(|_| self.width()),
        }
    }

    pub fn sint(&self) -> Result<i64, Fault> {
        match self.payload.len() {
            4 => self.i32().map(i64::from),
            _ => self.i64().map_err(|_| self.width()),
        }
    }

    const fn width(&self) -> Fault {
        Fault::Width {
            have: self.payload.len(),
        }
    }

    /// A string that ends with its zero byte, as the kernel puts it.
    pub fn str(&self) -> Result<&'a str, Fault> {
        self.payload
            .strip_suffix(&[0])
            .ok_or(Fault::Unterminated)
            .and_then(text)
    }

    /// A string with or without its closing zero byte: the reader of an
    /// attribute with `checks: { unterminated-ok: true }` in its spec.
    pub fn str_unterminated_ok(&self) -> Result<&'a str, Fault> {
        text(self.payload.strip_suffix(&[0]).unwrap_or(self.payload))
    }

    pub fn flag(&self) -> Result<(), Fault> {
        self.array::<0>().map(drop)
    }
}

fn text(x: &[u8]) -> Result<&str, Fault> {
    match x.iter().position(|x| *x == 0) {
        Some(at) => Err(Fault::Nul { at }),
        None => core::str::from_utf8(x).map_err(Fault::Utf8),
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attr, Attrs, Error, Fault, Nest, put};
    use test_case::test_case;

    fn walk(payload: &[u8]) -> Vec<Result<Attr<'_>, Error>> {
        Attrs::new("set", payload).collect()
    }

    fn not_utf8(x: &[u8]) -> core::str::Utf8Error {
        core::str::from_utf8(x).unwrap_err()
    }

    fn one(payload: &[u8]) -> Attr<'_> {
        Attr { kind: 1, payload }
    }

    #[test]
    fn the_walk_masks_the_nested_and_byte_order_bits() {
        let xs = [8, 0, 0x02, 0xc0, 1, 2, 3, 4];

        assert_eq!(
            walk(&xs),
            vec![Ok(Attr {
                kind: 2,
                payload: &[1, 2, 3, 4],
            })]
        );
    }

    #[test]
    fn the_walk_skips_the_pad_and_accepts_a_last_attribute_with_no_pad() {
        let xs = [5, 0, 1, 0, 9, 0, 0, 0, 5, 0, 2, 0, 7];

        assert_eq!(
            walk(&xs),
            vec![
                Ok(Attr {
                    kind: 1,
                    payload: &[9],
                }),
                Ok(Attr {
                    kind: 2,
                    payload: &[7],
                }),
            ]
        );
    }

    #[test]
    fn a_short_header_is_an_error_and_ends_the_walk() {
        assert_eq!(
            walk(&[8, 0, 1]),
            vec![Err(Error::Truncated {
                set: "set",
                need: 4,
                have: 3,
            })]
        );
    }

    #[test]
    fn a_length_past_the_end_is_an_error() {
        assert_eq!(
            walk(&[9, 0, 1, 0, 1, 2, 3, 4]),
            vec![Err(Error::Truncated {
                set: "set",
                need: 9,
                have: 8,
            })]
        );
    }

    #[test]
    fn a_length_below_the_header_is_an_error() {
        assert_eq!(
            walk(&[2, 0, 1, 0]),
            vec![Err(Error::Truncated {
                set: "set",
                need: 4,
                have: 4,
            })]
        );
    }

    #[test_case(&7_u32.to_ne_bytes(), Ok(7) ; "four bytes")]
    #[test_case(&[1, 2], Err(Fault::Length { need: 4, have: 2 }) ; "two bytes")]
    #[test_case(&7_u64.to_ne_bytes(), Err(Fault::Length { need: 4, have: 8 }) ; "eight bytes")]
    fn a_u32_reader_takes_only_four_bytes(payload: &[u8], read: Result<u32, Fault>) {
        assert_eq!(one(payload).u32(), read);
    }

    #[test]
    fn a_u16_be_reader_reads_big_endian() {
        assert_eq!(one(&[0, 7]).u16_be(), Ok(7));
    }

    #[test]
    fn an_i8_reader_keeps_the_sign() {
        assert_eq!(one(&[0xff]).i8(), Ok(-1));
    }

    #[test_case(&7_u32.to_ne_bytes(), Ok(7) ; "four bytes")]
    #[test_case(&7_u64.to_ne_bytes(), Ok(7) ; "eight bytes")]
    #[test_case(&[1, 2], Err(Fault::Width { have: 2 }) ; "two bytes")]
    fn uint_takes_4_or_8_bytes(payload: &[u8], read: Result<u64, Fault>) {
        assert_eq!(one(payload).uint(), read);
    }

    #[test_case(&(-7_i32).to_ne_bytes(), Ok(-7) ; "four bytes")]
    #[test_case(&[0; 6], Err(Fault::Width { have: 6 }) ; "six bytes")]
    fn sint_takes_4_or_8_bytes(payload: &[u8], read: Result<i64, Fault>) {
        assert_eq!(one(payload).sint(), read);
    }

    #[test_case(b"ab\0", Ok("ab") ; "one nul")]
    #[test_case(b"ab", Err(Fault::Unterminated) ; "no nul")]
    #[test_case(b"", Err(Fault::Unterminated) ; "no bytes")]
    #[test_case(b"ab\0\0", Err(Fault::Nul { at: 2 }) ; "two nuls")]
    #[test_case(b"a\0b\0", Err(Fault::Nul { at: 1 }) ; "inner nul")]
    #[test_case(b"\0b\0", Err(Fault::Nul { at: 0 }) ; "leading nul")]
    #[test_case(&[0xff, 0], Err(Fault::Utf8(not_utf8(&[0xff]))) ; "not utf8")]
    fn a_string_loses_one_trailing_nul(payload: &[u8], read: Result<&str, Fault>) {
        assert_eq!(one(payload).str(), read);
    }

    #[test_case(b"ab\0", Ok("ab") ; "one nul")]
    #[test_case(b"ab", Ok("ab") ; "no nul")]
    #[test_case(b"", Ok("") ; "no bytes")]
    #[test_case(b"a\0b", Err(Fault::Nul { at: 1 }) ; "inner nul")]
    fn an_unterminated_ok_string_may_lack_its_nul(payload: &[u8], read: Result<&str, Fault>) {
        assert_eq!(one(payload).str_unterminated_ok(), read);
    }

    #[test]
    fn a_bad_byte_after_valid_bytes_gives_its_offset() {
        assert!(matches!(one(b"ab\xffcd\0").str(), Err(Fault::Utf8(x)) if x.valid_up_to() == 2));
    }

    #[test_case(&[], Ok(()) ; "no bytes")]
    #[test_case(&[1], Err(Fault::Length { need: 0, have: 1 }) ; "one byte")]
    fn a_flag_has_no_payload(payload: &[u8], read: Result<(), Fault>) {
        assert_eq!(one(payload).flag(), read);
    }

    #[test]
    fn a_nest_reads_back_its_attributes() {
        let mut buf = vec![];

        let x = Nest::begin(&mut buf, 3);

        put(&mut buf, 1, &[5]).unwrap();

        x.end(&mut buf).unwrap();

        let [Ok(outer)]: [_; 1] = walk(&buf).try_into().unwrap() else {
            panic!("one attribute");
        };

        assert_eq!(
            (outer.kind(), outer.nested("inner").collect::<Vec<_>>()),
            (
                3,
                vec![Ok(Attr {
                    kind: 1,
                    payload: &[5],
                })]
            )
        );
    }
}
