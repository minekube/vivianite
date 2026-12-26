use crate::Error;

/// Reads big endian values from a slice. The position doesn't move when something is missing.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

macro_rules! numbers {
    ($($name:ident: $type:ty),*) => {
        $(
            #[inline]
            pub fn $name(&mut self) -> Result<$type, Error> {
                self.array().map(<$type>::from_be_bytes)
            }
        )*
    };
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    /// Goes to an absolute position, at most to the end
    pub fn seek(&mut self, position: usize) {
        self.position = position.min(self.data.len());
    }

    /// What is left
    pub fn rest(&self) -> &'a [u8] {
        self.data.get(self.position..).unwrap_or_default()
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.position)
    }

    #[inline]
    pub fn take(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let taken = self.rest().get(..length).ok_or(Error::End)?;
        self.position += length;
        Ok(taken)
    }

    #[inline]
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let taken = *self.rest().first_chunk::<N>().ok_or(Error::End)?;
        self.position += N;
        Ok(taken)
    }

    numbers!(u8: u8, i8: i8, u16: u16, i16: i16, i32: i32, i64: i64, f32: f32, f64: f64, u128: u128);
}
