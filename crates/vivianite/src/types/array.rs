use super::{Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

boxed!(Vec<u8>, Option<Vec<u8>>);

/// Bytes, with their number in front of them if it isn't fixed
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/ByteArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct ByteArray {
    length: Option<usize>,
    max: usize,
}

impl ByteArray {
    pub const ANY: Self = Self::with_max(usize::MAX);

    pub const fn fixed(length: usize) -> Self {
        Self { length: Some(length), max: length }
    }

    pub const fn with_max(max: usize) -> Self {
        Self { length: None, max }
    }

    fn check(&self, length: usize) -> Result<usize, Error> {
        if length > self.max || self.length.is_some_and(|it| it != length) {
            return Err(ErrorKind::Limit("an array of bytes").into());
        }
        Ok(length)
    }
}

impl Type for ByteArray {
    type Value = Vec<u8>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        let length = match self.length {
            Some(length) => length,
            None => self.check(VarInt::get_length(input)?)?,
        };
        Ok(input.take(length)?.to_vec())
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<u8>) -> Result<(), Error> {
        self.check(value.len())?;
        if self.length.is_none() {
            VarInt::put_length(output, value.len())?;
        }
        output.extend_from_slice(value);
        Ok(())
    }
}

/// Everything up to the end of the packet
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/RemainingBytesType.java
#[derive(Debug, Clone, Copy)]
pub struct RemainingBytes {
    pub max: usize,
}

impl RemainingBytes {
    pub const ANY: Self = Self { max: usize::MAX };

    fn check(&self, length: usize) -> Result<(), Error> {
        if length > self.max { Err(ErrorKind::Limit("the rest of the packet").into()) } else { Ok(()) }
    }
}

impl Type for RemainingBytes {
    type Value = Vec<u8>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        self.check(input.remaining())?;
        let rest = input.remaining();
        Ok(input.take(rest)?.to_vec())
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<u8>) -> Result<(), Error> {
        self.check(value.len())?;
        output.extend_from_slice(value);
        Ok(())
    }
}
