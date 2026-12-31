use super::{Type, UnsignedInt, VarInt, VarLong};
use crate::math::round;
use crate::value::boxed;
use crate::{Error, Input};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/Vector3d.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vector {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

boxed!(Option<BlockPosition>, Vector, BlockChange, Vec<BlockChange>);

/// One of the sides of a block
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/BlockFace.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFace {
    NORTH,
    SOUTH,
    EAST,
    WEST,
    TOP,
    BOTTOM,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl BlockFace {
    pub fn opposite(self) -> Self {
        match self {
            Self::NORTH => Self::SOUTH,
            Self::SOUTH => Self::NORTH,
            Self::EAST => Self::WEST,
            Self::WEST => Self::EAST,
            Self::TOP => Self::BOTTOM,
            Self::BOTTOM => Self::TOP,
        }
    }

    pub fn axis(self) -> Axis {
        match self {
            Self::NORTH | Self::SOUTH => Axis::Z,
            Self::EAST | Self::WEST => Axis::X,
            Self::TOP | Self::BOTTOM => Axis::Y,
        }
    }
}

impl BlockPosition {
    /// The block at one of its sides, `getRelative`
    pub fn relative(self, face: BlockFace) -> Self {
        let (x, y, z) = match face {
            BlockFace::NORTH => (0, 0, -1),
            BlockFace::SOUTH => (0, 0, 1),
            BlockFace::EAST => (1, 0, 0),
            BlockFace::WEST => (-1, 0, 0),
            BlockFace::TOP => (0, 1, 0),
            BlockFace::BOTTOM => (0, -1, 0),
        };
        Self { x: self.x.wrapping_add(x), y: self.y.wrapping_add(y), z: self.z.wrapping_add(z) }
    }
}

/// Three numbers of 15 bits and what they are multiplied with
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/math/LowPrecisionVectorType.java
#[derive(Debug, Clone, Copy)]
pub struct LowPrecisionVector;

const MAX_QUANTIZED: f64 = 32_766.0;
const SCALE_BITS: u32 = 2;
const SCALE_MASK: i64 = 3;
const CONTINUES: i64 = 4;
const MAX_VECTOR: f64 = ((1i64 << 34) - 1) as f64;

fn unpack(packed: i64) -> f64 {
    ((packed & 0x7FFF) as f64).min(MAX_QUANTIZED) * 2.0 / MAX_QUANTIZED - 1.0
}

fn pack(value: f64) -> i64 {
    round((value * 0.5 + 0.5) * MAX_QUANTIZED)
}

impl Type for LowPrecisionVector {
    type Value = Vector;

    fn read(&self, input: &mut Input<'_>) -> Result<Vector, Error> {
        let first = i64::from(input.u8()?);
        if first == 0 {
            return Ok(Vector { x: 0.0, y: 0.0, z: 0.0 });
        }
        let second = i64::from(input.u8()?);
        let packed = UnsignedInt.read(input)? << 16 | second << 8 | first;
        let mut scale = first & SCALE_MASK;
        if first & CONTINUES != 0 {
            scale |= i64::from(VarInt::get(input)? as u32) << SCALE_BITS;
        }
        let scale = scale as f64;
        Ok(Vector { x: unpack(packed >> 3) * scale, y: unpack(packed >> 18) * scale, z: unpack(packed >> 33) * scale })
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vector) -> Result<(), Error> {
        let [x, y, z] = [value.x, value.y, value.z].map(|it| if it.is_nan() { 0.0 } else { it.clamp(-MAX_VECTOR, MAX_VECTOR) });
        let largest = x.abs().max(y.abs().max(z.abs()));
        if largest < 1.0 / MAX_QUANTIZED {
            output.push(0);
            return Ok(());
        }
        let scale = largest.ceil() as i64;
        let continues = scale & SCALE_MASK != scale;
        let scale_bits = if continues { scale & SCALE_MASK | CONTINUES } else { scale };
        let [x, y, z] = [x, y, z].map(|it| pack(it / scale as f64));
        let packed = scale_bits | x << 3 | y << 18 | z << 33;
        output.extend_from_slice(&[packed as u8, (packed >> 8) as u8]);
        output.extend_from_slice(&((packed >> 16) as i32).to_be_bytes());
        if continues {
            VarInt::put(output, (scale >> SCALE_BITS) as i32);
        }
        Ok(())
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/BlockPosition.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockPosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/math/BlockPositionType1_14.java
#[derive(Debug, Clone, Copy)]
pub struct BlockPosition1_14;

impl Type for BlockPosition1_14 {
    type Value = BlockPosition;

    fn read(&self, input: &mut Input<'_>) -> Result<BlockPosition, Error> {
        let packed = input.i64()?;
        Ok(BlockPosition { x: (packed >> 38) as i32, y: (packed << 52 >> 52) as i32, z: (packed << 26 >> 38) as i32 })
    }

    fn write(&self, output: &mut Vec<u8>, value: &BlockPosition) -> Result<(), Error> {
        let [x, y, z] = [value.x, value.y, value.z].map(i64::from);
        let packed = (x & 0x3FF_FFFF) << 38 | (y & 0xFFF) | (z & 0x3FF_FFFF) << 12;
        output.extend_from_slice(&packed.to_be_bytes());
        Ok(())
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/math/BlockPositionType1_8.java
#[derive(Debug, Clone, Copy)]
pub struct BlockPosition1_8;

impl Type for BlockPosition1_8 {
    type Value = BlockPosition;

    fn read(&self, input: &mut Input<'_>) -> Result<BlockPosition, Error> {
        let packed = input.i64()?;
        Ok(BlockPosition { x: (packed >> 38) as i32, y: (packed << 26 >> 52) as i32, z: (packed << 38 >> 38) as i32 })
    }

    fn write(&self, output: &mut Vec<u8>, value: &BlockPosition) -> Result<(), Error> {
        let [x, y, z] = [value.x, value.y, value.z].map(i64::from);
        let packed = (x & 0x3FF_FFFF) << 38 | (y & 0xFFF) << 26 | (z & 0x3FF_FFFF);
        output.extend_from_slice(&packed.to_be_bytes());
        Ok(())
    }
}

/// The coordinates of a chunk, x in the lower half
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkPosition(pub i64);

impl ChunkPosition {
    pub(crate) fn new(x: i32, z: i32) -> Self {
        Self(i64::from(z) << 32 | i64::from(x as u32))
    }

    pub fn x(self) -> i32 {
        self.0 as i32
    }

    pub fn z(self) -> i32 {
        (self.0 >> 32) as i32
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/math/ChunkPositionType.java
#[derive(Debug, Clone, Copy)]
pub struct Chunk;

impl Type for Chunk {
    type Value = ChunkPosition;

    fn read(&self, input: &mut Input<'_>) -> Result<ChunkPosition, Error> {
        Ok(ChunkPosition(input.i64()?))
    }

    fn write(&self, output: &mut Vec<u8>, value: &ChunkPosition) -> Result<(), Error> {
        output.extend_from_slice(&value.0.to_be_bytes());
        Ok(())
    }
}

/// A block of a world
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/GlobalBlockPosition.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalBlockPosition {
    pub dimension: String,
    pub position: BlockPosition,
}

crate::value::boxed!(GlobalBlockPosition, Option<GlobalBlockPosition>);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/math/GlobalBlockPositionType.java
#[derive(Debug, Clone, Copy)]
pub struct GlobalPosition;

impl Type for GlobalPosition {
    type Value = GlobalBlockPosition;

    fn read(&self, input: &mut Input<'_>) -> Result<GlobalBlockPosition, Error> {
        Ok(GlobalBlockPosition { dimension: super::Text::MAX.read(input)?, position: BlockPosition1_14.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &GlobalBlockPosition) -> Result<(), Error> {
        super::Text::MAX.write(output, &value.dimension)?;
        BlockPosition1_14.write(output, &value.position)
    }
}

/// A block of a section, until 1.16.1 of a chunk, that has another state now
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/BlockChangeRecord1_8.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/BlockChangeRecord1_16_2.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockChange {
    pub x: u8,
    pub y: i16,
    pub z: u8,
    pub block: i32,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/block/BlockChangeRecordType.java
#[derive(Debug, Clone, Copy)]
pub struct OldBlockChange;

impl Type for OldBlockChange {
    type Value = BlockChange;

    fn read(&self, input: &mut Input<'_>) -> Result<BlockChange, Error> {
        let position = input.i16()?.cast_unsigned();
        let (x, y, z) = ((position >> 12) as u8, (position & 0xFF).cast_signed(), (position >> 8 & 0xF) as u8);
        Ok(BlockChange { x, y, z, block: VarInt::get(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &BlockChange) -> Result<(), Error> {
        let position = u16::from(value.x) << 12 | u16::from(value.z) << 8 | value.y.cast_unsigned();
        output.extend_from_slice(&position.to_be_bytes());
        VarInt::put(output, value.block);
        Ok(())
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/block/VarLongBlockChangeRecordType.java
#[derive(Debug, Clone, Copy)]
pub struct VarLongBlockChange;

impl Type for VarLongBlockChange {
    type Value = BlockChange;

    fn read(&self, input: &mut Input<'_>) -> Result<BlockChange, Error> {
        let packed = VarLong.read(input)?;
        let (x, y, z) = ((packed >> 8 & 0xF) as u8, (packed & 0xF) as i16, (packed >> 4 & 0xF) as u8);
        Ok(BlockChange { x, y, z, block: (packed as u64 >> 12) as i32 })
    }

    fn write(&self, output: &mut Vec<u8>, value: &BlockChange) -> Result<(), Error> {
        let position = i64::from(value.x) << 8 | i64::from(value.z) << 4 | i64::from(value.y);
        VarLong.write(output, &(i64::from(value.block) << 12 | position))
    }
}
