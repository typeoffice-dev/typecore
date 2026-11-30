//! A big-endian cursor over a byte slice, failing instead of reading past its end.

use super::MtxError;

pub(super) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub(super) fn position(&self) -> usize {
        self.pos
    }

    pub(super) fn bytes(&mut self, n: usize) -> Result<&'a [u8], MtxError> {
        let end = self.pos.checked_add(n).ok_or(MtxError::Truncated)?;
        let out = self.data.get(self.pos..end).ok_or(MtxError::Truncated)?;
        self.pos = end;
        Ok(out)
    }

    /// The bytes read since `start`, a position this reader reported.
    pub(super) fn since(&self, start: usize) -> &'a [u8] {
        self.data.get(start..self.pos).unwrap_or_default()
    }

    pub(super) fn peek_u8(&self) -> Result<u8, MtxError> {
        self.data.get(self.pos).copied().ok_or(MtxError::Truncated)
    }

    pub(super) fn u8(&mut self) -> Result<u8, MtxError> {
        Ok(self.bytes(1)?[0])
    }

    pub(super) fn u16(&mut self) -> Result<u16, MtxError> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub(super) fn i16(&mut self) -> Result<i16, MtxError> {
        let b = self.bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    pub(super) fn u32(&mut self) -> Result<u32, MtxError> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A 255USHORT (section 6.1.1).
    pub(super) fn u16_255(&mut self) -> Result<u16, MtxError> {
        Ok(match self.u8()? {
            253 => self.u16()?,
            255 => 253 + u16::from(self.u8()?),
            254 => 506 + u16::from(self.u8()?),
            code => u16::from(code),
        })
    }

    /// A 255SHORT (section 6.1.2).
    pub(super) fn i16_255(&mut self) -> Result<i16, MtxError> {
        let mut code = self.u8()?;
        if code == 253 {
            return self.i16();
        }
        let negative = code == 250;
        if negative {
            code = self.u8()?;
        }
        let magnitude: i32 = match code {
            255 => 250 + i32::from(self.u8()?),
            254 => 500 + i32::from(self.u8()?),
            code => i32::from(code),
        };
        let value = if negative { -magnitude } else { magnitude };
        i16::try_from(value).map_err(|_| MtxError::Malformed("255SHORT value"))
    }
}

#[cfg(test)]
mod tests {
    use super::Reader;

    #[test]
    fn the_255_types_read_every_code() {
        let mut r = Reader::new(&[7, 255, 0, 254, 1, 253, 0x12, 0x34]);
        assert_eq!(r.u16_255().unwrap(), 7);
        assert_eq!(r.u16_255().unwrap(), 253);
        assert_eq!(r.u16_255().unwrap(), 507);
        assert_eq!(r.u16_255().unwrap(), 0x1234);
        let mut r = Reader::new(&[9, 250, 9, 255, 5, 250, 254, 5, 253, 0xFF, 0xFE]);
        assert_eq!(r.i16_255().unwrap(), 9);
        assert_eq!(r.i16_255().unwrap(), -9);
        assert_eq!(r.i16_255().unwrap(), 255);
        assert_eq!(r.i16_255().unwrap(), -505);
        assert_eq!(r.i16_255().unwrap(), -2);
    }
}
