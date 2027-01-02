use super::Type;
use crate::{Error, ErrorKind, Input};

/// The values have the types of Java, so what a step writes into them is cut in the same way
macro_rules! numbers {
    ($($(#[$doc:meta])* $name:ident: $value:ty, |$input:ident| $read:expr, |$it:ident| $write:expr;)*) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy)]
            pub struct $name;

            impl Type for $name {
                type Value = $value;

                #[inline]
                fn read(&self, $input: &mut Input<'_>) -> Result<$value, Error> {
                    Ok($read)
                }

                #[inline]
                fn write(&self, output: &mut Vec<u8>, value: &$value) -> Result<(), Error> {
                    let $it = *value;
                    output.extend_from_slice(&$write);
                    Ok(())
                }
            }
        )*
    };
}

numbers! {
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/BooleanType.java
    Boolean: bool, |input| input.i8()? != 0, |it| [u8::from(it)];
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/ByteType.java
    Byte: i8, |input| input.i8()?, |it| it.to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/UnsignedByteType.java
    UnsignedByte: i16, |input| input.u8()?.into(), |it| (it as u8).to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/ShortType.java
    Short: i16, |input| input.i16()?, |it| it.to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/UnsignedShortType.java
    UnsignedShort: i32, |input| input.u16()?.into(), |it| (it as u16).to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/IntType.java
    Int: i32, |input| input.i32()?, |it| it.to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/UnsignedIntType.java
    UnsignedInt: i64, |input| i64::from(input.i32()?) & 0xFFFF_FFFF, |it| (it as i32).to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/LongType.java
    Long: i64, |input| input.i64()?, |it| it.to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/FloatType.java
    Float: f32, |input| input.f32()?, |it| it.to_be_bytes();
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/DoubleType.java
    Double: f64, |input| input.f64()?, |it| it.to_be_bytes();
}

/// Seven bits in each byte, the lowest first
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/VarIntType.java
#[derive(Debug, Clone, Copy)]
pub struct VarInt;

impl VarInt {
    #[inline]
    pub fn get(input: &mut Input<'_>) -> Result<i32, Error> {
        let mut value = 0;
        for shift in [0, 7, 14, 21, 28] {
            let byte = input.u8()?;
            value |= u32::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(value as i32);
            }
        }
        Err(ErrorKind::Malformed("a number of variable length").into())
    }

    #[inline]
    pub fn put(output: &mut Vec<u8>, value: i32) {
        let mut rest = value as u32;
        while rest >= 0x80 {
            output.push(rest as u8 | 0x80);
            rest >>= 7;
        }
        output.push(rest as u8);
    }

    /// How many bytes [Self::put] writes
    pub(crate) fn size(value: i32) -> usize {
        ((value as u32 | 1).ilog2() / 7 + 1) as usize
    }

    /// A length: negative ones are an error, as Java can't make an array of them
    pub(crate) fn get_length(input: &mut Input<'_>) -> Result<usize, Error> {
        usize::try_from(Self::get(input)?).map_err(|_| ErrorKind::Malformed("a length").into())
    }

    pub(crate) fn put_length(output: &mut Vec<u8>, length: usize) -> Result<(), Error> {
        Self::put(output, i32::try_from(length).map_err(|_| ErrorKind::Limit("a length"))?);
        Ok(())
    }
}

impl Type for VarInt {
    type Value = i32;

    fn read(&self, input: &mut Input<'_>) -> Result<i32, Error> {
        Self::get(input)
    }

    fn write(&self, output: &mut Vec<u8>, value: &i32) -> Result<(), Error> {
        Self::put(output, *value);
        Ok(())
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/VarLongType.java
#[derive(Debug, Clone, Copy)]
pub struct VarLong;

impl Type for VarLong {
    type Value = i64;

    fn read(&self, input: &mut Input<'_>) -> Result<i64, Error> {
        let mut value = 0;
        for index in 0..10 {
            let byte = input.u8()?;
            value |= u64::from(byte & 0x7F) << (index * 7);
            if byte & 0x80 == 0 {
                return Ok(value as i64);
            }
        }
        Err(ErrorKind::Malformed("a number of variable length").into())
    }

    fn write(&self, output: &mut Vec<u8>, value: &i64) -> Result<(), Error> {
        let mut rest = *value as u64;
        while rest >= 0x80 {
            output.push(rest as u8 | 0x80);
            rest >>= 7;
        }
        output.push(rest as u8);
        Ok(())
    }
}

/// 0 is nothing, all others are one too high
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/OptionalVarIntType.java
#[derive(Debug, Clone, Copy)]
pub struct OptionalVarInt;

impl Type for OptionalVarInt {
    type Value = Option<i32>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<i32>, Error> {
        Ok(match VarInt::get(input)? {
            0 => None,
            value => Some(value.wrapping_sub(1)),
        })
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<i32>) -> Result<(), Error> {
        VarInt::put(output, value.map_or(0, |it| it.wrapping_add(1)));
        Ok(())
    }
}
