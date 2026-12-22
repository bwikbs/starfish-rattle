pub fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Reader(data.get(at..)?).u16()
}

pub fn i16_at(data: &[u8], at: usize) -> Option<i16> {
    Some(u16_at(data, at)? as i16)
}

pub fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let mut r = Reader(data.get(at..)?);
    Some(u32::from(r.u16()?) << 16 | u32::from(r.u16()?))
}

/// The bytes not read yet. A read past the end is `None` and consumes nothing.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let taken = self.0.get(..count)?;
        self.0 = self.0.get(count..)?;
        Some(taken)
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }
}
