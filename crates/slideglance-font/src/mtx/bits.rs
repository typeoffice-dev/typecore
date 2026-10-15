//! The bit readers MicroType Express uses: most significant bit first for LZCOMP, least
//! significant bit first for the magnitude dependent values of `hdmx` and `VDMX`.

use super::MtxError;

/// Bits from the most significant down (the sample code's `BITIO`).
pub(super) struct BitReader<'a> {
    data: &'a [u8],
    index: usize,
    buffer: u16,
    count: u8,
}

impl<'a> BitReader<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            index: 0,
            buffer: 0,
            count: 0,
        }
    }

    pub(super) fn bit(&mut self) -> Result<bool, MtxError> {
        if self.count == 0 {
            let byte = *self.data.get(self.index).ok_or(MtxError::Truncated)?;
            self.index += 1;
            self.buffer = u16::from(byte);
            self.count = 8;
        }
        self.count -= 1;
        self.buffer <<= 1;
        Ok(self.buffer & 0x100 != 0)
    }

    /// Whether every byte has been read from, the last perhaps in part.
    pub(super) fn at_last_byte(&self) -> bool {
        self.index == self.data.len()
    }

    /// `n` bits as a number, the first read the most significant.
    pub(super) fn value(&mut self, n: u32) -> Result<u32, MtxError> {
        let mut value = 0;
        for _ in 0..n {
            value = (value << 1) | u32::from(self.bit()?);
        }
        Ok(value)
    }
}

/// Magnitude dependent values (section 5.3), bits from the least significant up.
pub(super) struct MagnitudeReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl<'a> MagnitudeReader<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self { data, bit: 0 }
    }

    fn next_bit(&mut self) -> Result<bool, MtxError> {
        let byte = *self.data.get(self.bit / 8).ok_or(MtxError::Truncated)?;
        let set = byte >> (self.bit % 8) & 1 == 1;
        self.bit += 1;
        Ok(set)
    }

    /// The next value: as many ones as its magnitude, a zero, then a sign bit unless the
    /// value is zero.
    pub(super) fn value(&mut self) -> Result<i32, MtxError> {
        let mut magnitude = 0i32;
        while self.next_bit()? {
            magnitude += 1;
            if magnitude > i32::from(u16::MAX) {
                return Err(MtxError::Malformed("magnitude dependent value"));
            }
        }
        if magnitude == 0 {
            return Ok(0);
        }
        Ok(if self.next_bit()? {
            -magnitude
        } else {
            magnitude
        })
    }

    /// The byte after the last one a value was read from.
    pub(super) fn next_byte(&self) -> usize {
        self.bit.div_ceil(8)
    }
}

#[cfg(test)]
mod tests {
    use super::MagnitudeReader;

    /// The decoding example of section 5.3.1.
    #[test]
    fn the_specifications_magnitude_example_reads_its_values() {
        let data = [0x90, 0x48, 0x84];
        let mut r = MagnitudeReader::new(&data);
        let values: Vec<i32> = (0..13).map(|_| r.value().unwrap()).collect();
        assert_eq!(values, [0, 0, 0, 0, 1, 1, 0, 1, 1, 0, 1, 0, 0]);
    }

    #[test]
    fn a_value_carries_its_sign_after_its_magnitude() {
        // +2 (1100), -1 (101), 0 (0), LSB first: 0,0,1,1 | 1,0,1 | 0
        let data = [0b0101_0011];
        let mut r = MagnitudeReader::new(&data);
        assert_eq!(r.value().unwrap(), 2);
        assert_eq!(r.value().unwrap(), -1);
        assert_eq!(r.value().unwrap(), 0);
        assert_eq!(r.next_byte(), 1);
    }
}
