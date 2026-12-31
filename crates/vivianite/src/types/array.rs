use std::any::TypeId;

use super::{Type, VarInt};
use crate::value::{Stored, boxed};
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

/// Something that could be missing, where nobody can handle that. Java fails later, when it looks at it.
#[derive(Debug, Clone, Copy)]
pub struct Present<T>(pub T);

impl<V: Clone + Stored, T: Type<Value = Option<V>>> Type for Present<T> {
    type Value = V;

    fn read(&self, input: &mut Input<'_>) -> Result<V, Error> {
        self.0.read(input)?.ok_or_else(|| ErrorKind::Malformed("something that isn't there").into())
    }

    fn write(&self, output: &mut Vec<u8>, value: &V) -> Result<(), Error> {
        self.0.write(output, &Some(value.clone()))
    }
}

/// A number of values and then the values. There can't be more of them than bytes, as each needs at least one.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/ArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct Array<T>(pub T);

impl<T: Type> Type for Array<T>
where
    Vec<T::Value>: Stored,
{
    type Value = Vec<T::Value>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<T::Value>, Error> {
        let length = VarInt::get_length(input)?;
        let mut all = Vec::new();
        for _ in 0..length {
            all.push(self.0.read(input)?);
        }
        Ok(all)
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<T::Value>) -> Result<(), Error> {
        VarInt::put_length(output, value.len())?;
        value.iter().try_for_each(|it| self.0.write(output, it))
    }

    fn base(&self) -> TypeId {
        TypeId::of::<AnyArray>()
    }
}

/// All arrays are of the same class in Java, whatever their limit is: only what they give tells them apart
struct AnyArray;

/// One that can't have more than so many when it is read
#[derive(Debug, Clone, Copy)]
pub struct ShortArray<T>(pub T, pub usize);

impl<T: Type> Type for ShortArray<T>
where
    Vec<T::Value>: Stored,
{
    type Value = Vec<T::Value>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<T::Value>, Error> {
        let length = VarInt::get_length(input)?;
        if length > self.1 {
            return Err(ErrorKind::Limit("an array").into());
        }
        (0..length).map(|_| self.0.read(input)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<T::Value>) -> Result<(), Error> {
        VarInt::put_length(output, value.len())?;
        value.iter().try_for_each(|it| self.0.write(output, it))
    }

    fn base(&self) -> TypeId {
        TypeId::of::<AnyArray>()
    }
}

boxed!(Vec<String>, Vec<i32>, Vec<f32>, Vec<bool>);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/VarIntArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct VarIntArray;

impl Type for VarIntArray {
    type Value = Vec<i32>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<i32>, Error> {
        let length = VarInt::get_length(input)?;
        if length > input.remaining() {
            return Err(ErrorKind::Limit("an array of numbers").into());
        }
        (0..length).map(|_| VarInt::get(input)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<i32>) -> Result<(), Error> {
        VarInt::put_length(output, value.len())?;
        value.iter().for_each(|&it| VarInt::put(output, it));
        Ok(())
    }
}

/// Numbers of 32 bits
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/IntArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct IntArray;

impl Type for IntArray {
    type Value = Vec<i32>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<i32>, Error> {
        let length = VarInt::get_length(input)?;
        if length > input.remaining() / 4 {
            return Err(ErrorKind::Limit("an array of numbers").into());
        }
        (0..length).map(|_| super::Int.read(input)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<i32>) -> Result<(), Error> {
        VarInt::put_length(output, value.len())?;
        value.iter().for_each(|it| output.extend_from_slice(&it.to_be_bytes()));
        Ok(())
    }
}

/// Numbers of 64 bits
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/LongArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct LongArray;

boxed!(Vec<i64>);

impl Type for LongArray {
    type Value = Vec<i64>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<i64>, Error> {
        let length = VarInt::get_length(input)?;
        if length > input.remaining() / 8 {
            return Err(ErrorKind::Limit("an array of numbers").into());
        }
        (0..length).map(|_| super::Long.read(input)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<i64>) -> Result<(), Error> {
        VarInt::put_length(output, value.len())?;
        output.extend(value.iter().flat_map(|it| it.to_be_bytes()));
        Ok(())
    }
}
