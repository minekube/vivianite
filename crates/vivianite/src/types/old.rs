//! What only clients before 1.8 know

use super::{BlockPosition, CompoundTag, Type};
use crate::nbt::Compound;
use crate::{Error, ErrorKind, Input};

/// How many ints there are stands in one byte
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/IntArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct ShortIntArray;

impl Type for ShortIntArray {
    type Value = Vec<i32>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<i32>, Error> {
        let length = usize::try_from(input.i8()?).map_err(|_| ErrorKind::Malformed("the number of ints"))?;
        (0..length).map(|_| Ok(input.i32()?)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<i32>) -> Result<(), Error> {
        output.push(value.len() as u8);
        value.iter().for_each(|it| output.extend_from_slice(&it.to_be_bytes()));
        Ok(())
    }
}

/// Bytes with their number in two bytes
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/ShortByteArrayType.java
#[derive(Debug, Clone, Copy)]
pub struct ShortByteArray;

impl Type for ShortByteArray {
    type Value = Vec<u8>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        let length = usize::try_from(input.i16()?).map_err(|_| ErrorKind::Malformed("the number of bytes"))?;
        Ok(input.take(length)?.to_vec())
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<u8>) -> Result<(), Error> {
        let length = i16::try_from(value.len()).map_err(|_| ErrorKind::Limit("an array of bytes"))?;
        output.extend_from_slice(&length.to_be_bytes());
        output.extend_from_slice(value);
        Ok(())
    }
}

/// A position in three numbers, whose height has another size in each packet
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/PositionVarYType.java
#[derive(Debug, Clone, Copy)]
pub enum PositionWithHeight {
    Byte,
    UnsignedByte,
    Short,
    Int,
}

impl Type for PositionWithHeight {
    type Value = BlockPosition;

    fn read(&self, input: &mut Input<'_>) -> Result<BlockPosition, Error> {
        let x = input.i32()?;
        let y = match self {
            Self::Byte => input.i8()?.into(),
            Self::UnsignedByte => input.u8()?.into(),
            Self::Short => input.i16()?.into(),
            Self::Int => input.i32()?,
        };
        Ok(BlockPosition { x, y, z: input.i32()? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &BlockPosition) -> Result<(), Error> {
        output.extend_from_slice(&value.x.to_be_bytes());
        match self {
            Self::Byte | Self::UnsignedByte => output.push(value.y as u8),
            Self::Short => output.extend_from_slice(&(value.y as i16).to_be_bytes()),
            Self::Int => output.extend_from_slice(&value.y.to_be_bytes()),
        }
        output.extend_from_slice(&value.z.to_be_bytes());
        Ok(())
    }
}

/// A tag that is packed with gzip, with its length in two bytes. None and an empty one are the same.
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/item/NBTType.java
#[derive(Debug, Clone, Copy)]
pub struct PackedTag;

/// How long a tag of a client can be when it is unpacked, as many as Java allows for one that isn't packed
const MAX_UNPACKED: usize = 2 * 1024 * 1024;
const TAG: CompoundTag = CompoundTag { is_trusted: false, has_name: true };
/// Level 6 is what Java takes if nobody says anything
const LEVEL: u8 = 6;

/// What `Deflater` makes: the content with a header and a sum
pub(crate) fn deflated(content: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(content, LEVEL)
}

/// What `GZIPOutputStream` makes
fn gzipped(content: &[u8]) -> Vec<u8> {
    let mut all = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];
    all.extend(miniz_oxide::deflate::compress_to_vec(content, LEVEL));
    all.extend_from_slice(&crc32(content).to_le_bytes());
    all.extend_from_slice(&(content.len() as u32).to_le_bytes());
    all
}

fn crc32(content: &[u8]) -> u32 {
    !content.iter().fold(u32::MAX, |sum, it| (0..8).fold(sum ^ u32::from(*it), |sum, _| sum >> 1 ^ (sum & 1).wrapping_neg() & 0xEDB8_8320))
}

/// `GZIPInputStream`. A tag says itself where it ends, so nobody gets to the sum behind it.
fn unzipped(input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
    const HAS_SUM: u8 = 2;
    const HAS_MORE: u8 = 4;
    const HAS_NAME: u8 = 8;
    const HAS_COMMENT: u8 = 16;
    if input.array::<3>()? != [0x1F, 0x8B, 8] {
        return Err(ErrorKind::Malformed("the beginning of a packed tag").into());
    }
    let flags = input.u8()?;
    input.take(6)?;
    if flags & HAS_MORE != 0 {
        let length = u16::from_le_bytes(input.array()?);
        input.take(length.into())?;
    }
    for it in [HAS_NAME, HAS_COMMENT] {
        if flags & it != 0 {
            while input.u8()? != 0 {}
        }
    }
    if flags & HAS_SUM != 0 {
        input.take(2)?;
    }
    let length = input.remaining();
    let packed = input.take(length)?;
    // Where it breaks off doesn't matter if the tag is there
    Ok(miniz_oxide::inflate::decompress_to_vec_with_limit(packed, MAX_UNPACKED).unwrap_or_else(|it| it.output))
}

impl Type for PackedTag {
    type Value = Option<Compound>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Compound>, Error> {
        let length = usize::try_from(input.i16()?).unwrap_or(0);
        if length == 0 {
            return Ok(None);
        }
        TAG.read(&mut Input::new(&unzipped(&mut Input::new(input.take(length)?, 0))?, 0))
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Compound>) -> Result<(), Error> {
        if value.is_none() {
            output.extend_from_slice(&(-1_i16).to_be_bytes());
            return Ok(());
        }
        let mut content = Vec::new();
        TAG.write(&mut content, value)?;
        let packed = gzipped(&content);
        // Java cuts the number off, and the client can't read anything after it
        let length = i16::try_from(packed.len()).map_err(|_| ErrorKind::Limit("the length of a packed tag"))?;
        output.extend_from_slice(&length.to_be_bytes());
        output.extend(packed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbt::Tag;

    #[test]
    fn packed_tags() -> Result<(), Error> {
        let mut tag = Compound::default();
        tag.put("a", Tag::Int(5));
        let mut bytes = Vec::new();
        PackedTag.write(&mut bytes, &Some(tag.clone()))?;
        assert_eq!(PackedTag.read(&mut Input::new(&bytes, 0))?, Some(tag.clone()));
        // The sum can be missing
        let end = bytes.len() - 8;
        bytes[1] -= 8;
        assert_eq!(PackedTag.read(&mut Input::new(&bytes[..end], 0))?, Some(tag));
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(PackedTag.read(&mut Input::new(&[0, 0], 0))?, None);
        assert!(PackedTag.read(&mut Input::new(&[0, 3, 1, 2, 3], 0)).is_err());
        Ok(())
    }
}
