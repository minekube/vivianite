//! What the client is told about an entity besides its place

use crate::item::components::RESOLVABLE_PROFILE;
use crate::item::shape::{Copying, Shape};
use crate::item::{Item, ItemType};
use crate::nbt::Tag;
use crate::particle::{Particle, ParticleType};
use crate::types::{TRUSTED_OPTIONAL_TAG, TRUSTED_TAG, Text, Type, VarInt, VarLong};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/entitydata/EntityData.java
#[derive(Debug, Clone)]
pub(crate) struct EntityData {
    pub(crate) index: i32,
    pub(crate) kind: i32,
    pub(crate) value: Data,
}

#[derive(Debug, Clone)]
pub(crate) enum Data {
    /// As it is written. Nobody has asked for it.
    Bytes(Vec<u8>),
    Item(Item),
    BlockState(i32),
    /// With 0 for no block at all
    OptionalBlockState(i32),
    Particle(Particle),
    Particles(Vec<Particle>),
    Text(Option<Tag>),
}

boxed!(Vec<EntityData>);

/// The type of a value
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// So many bytes
    Fixed(usize),
    VarInt,
    VarInts(usize),
    VarLong,
    Boolean,
    String,
    Text,
    OptionalText,
    Item,
    BlockState,
    OptionalBlockState,
    Particle,
    Particles,
    /// A boolean says whether so many bytes follow
    Optional(usize),
    OptionalGlobalPosition,
    Painting,
    Shape(&'static Shape),
}

/// `EntityDataTypes26_3`, by id
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/entitydata/types/EntityDataTypes26_3.java
pub(crate) static DATA_26_3: &[Kind] = &[
    Kind::Fixed(1), // Byte
    Kind::VarInt,
    Kind::VarLong,
    Kind::Fixed(4), // Float
    Kind::String,
    Kind::Text,
    Kind::OptionalText,
    Kind::Item,
    Kind::Boolean,
    Kind::Fixed(12), // Rotations
    Kind::Fixed(8),  // Position of a block
    Kind::Optional(8),
    Kind::VarInt,       // Direction
    Kind::Optional(16), // UUID
    Kind::BlockState,
    Kind::OptionalBlockState,
    Kind::Particle,
    Kind::Particles,
    Kind::VarInts(3), // Villager: type, profession and level
    Kind::VarInt,     // An optional number
    Kind::VarInt,     // Pose
    Kind::VarInt,     // Cat
    Kind::VarInt,     // Its sounds
    Kind::VarInt,     // Cow
    Kind::VarInt,     // Its sounds
    Kind::VarInt,     // Wolf
    Kind::VarInt,     // Its sounds
    Kind::VarInt,     // Frog
    Kind::VarInt,     // Pig
    Kind::VarInt,     // Its sounds
    Kind::VarInt,     // Chicken
    Kind::VarInt,     // Its sounds
    Kind::VarInt,     // Zombie nautilus
    Kind::OptionalGlobalPosition,
    Kind::Painting,
    Kind::VarInt,    // Sniffer
    Kind::VarInt,    // Armadillo
    Kind::VarInt,    // Copper golem
    Kind::VarInt,    // Its copper
    Kind::Fixed(12), // Vector
    Kind::Fixed(16), // Quaternion
    Kind::Shape(&RESOLVABLE_PROFILE),
    Kind::VarInt, // Main hand
    Kind::VarInt, // Dye
];

/// All data that are sent at once
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/EntityDataType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/EntityDataListType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/ModernEntityDataType.java
#[derive(Clone, Copy)]
pub(crate) struct EntityDataType {
    pub(crate) item: ItemType,
    pub(crate) particle: ParticleType,
    pub(crate) kinds: &'static [Kind],
}

const END: u8 = 255;

impl EntityDataType {
    fn value(&self, kind: Kind, input: &mut Input<'_>) -> Result<Data, Error> {
        let mut bytes = Vec::new();
        let mut var_ints =
            |input: &mut Input<'_>, count| (0..count).try_for_each(|_| VarInt::get(input).map(|it| VarInt::put(&mut bytes, it)));
        match kind {
            Kind::Fixed(length) => bytes.extend_from_slice(input.take(length)?),
            Kind::VarInt => var_ints(input, 1)?,
            Kind::VarInts(count) => var_ints(input, count)?,
            Kind::VarLong => VarLong.write(&mut bytes, &VarLong.read(input)?)?,
            Kind::Boolean => bytes.push((input.i8()? != 0).into()),
            Kind::String => Text::MAX.write(&mut bytes, &Text::MAX.read(input)?)?,
            Kind::Text => return TRUSTED_TAG.read(input).map(Data::Text),
            Kind::OptionalText => return TRUSTED_OPTIONAL_TAG.read(input).map(Data::Text),
            Kind::Item => return self.item.read(input).map(Data::Item),
            Kind::BlockState => return VarInt::get(input).map(Data::BlockState),
            Kind::OptionalBlockState => return VarInt::get(input).map(Data::OptionalBlockState),
            Kind::Particle => return self.particle.read(input).map(Data::Particle),
            Kind::Particles => {
                let length = VarInt::get_length(input)?;
                if length > input.remaining() {
                    return Err(ErrorKind::Limit("the number of particles").into());
                }
                return (0..length).map(|_| self.particle.read(input)).collect::<Result<_, _>>().map(Data::Particles);
            }
            Kind::Optional(length) => {
                let is_there = input.i8()? != 0;
                bytes.push(is_there.into());
                if is_there {
                    bytes.extend_from_slice(input.take(length)?);
                }
            }
            Kind::OptionalGlobalPosition => {
                let is_there = input.i8()? != 0;
                bytes.push(is_there.into());
                if is_there {
                    Text::MAX.write(&mut bytes, &Text::MAX.read(input)?)?;
                    bytes.extend_from_slice(input.take(8)?);
                }
            }
            Kind::Painting => {
                let id = VarInt::get(input)?;
                if id < 0 {
                    return Err(ErrorKind::Malformed("an id").into());
                }
                VarInt::put(&mut bytes, id);
                if id == 0 {
                    for _ in 0..2 {
                        VarInt::put(&mut bytes, VarInt::get(input)?); // Width and height
                    }
                    Text::MAX.write(&mut bytes, &Text::MAX.read(input)?)?; // Texture
                    for _ in 0..2 {
                        TRUSTED_OPTIONAL_TAG.write(&mut bytes, &TRUSTED_OPTIONAL_TAG.read(input)?)?; // Title and author
                    }
                }
            }
            Kind::Shape(shape) => shape.copy(input, &mut bytes, &Copying { components: self.item.1, rewriting: None, texts: None })?,
        }
        Ok(Data::Bytes(bytes))
    }
}

impl Type for EntityDataType {
    type Value = Vec<EntityData>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<EntityData>, Error> {
        let mut all = Vec::new();
        loop {
            let index = input.u8()?;
            if index == END {
                return Ok(all);
            }
            let kind = VarInt::get(input)?;
            let known = usize::try_from(kind).ok().and_then(|it| self.kinds.get(it));
            let value = self.value(*known.ok_or(ErrorKind::Malformed("the type of a value"))?, input)?;
            all.push(EntityData { index: index.into(), kind, value });
        }
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<EntityData>) -> Result<(), Error> {
        for data in value {
            output.push(data.index as u8);
            VarInt::put(output, data.kind);
            match &data.value {
                Data::Bytes(bytes) => output.extend_from_slice(bytes),
                Data::Item(item) => self.item.write(output, item)?,
                Data::BlockState(id) | Data::OptionalBlockState(id) => VarInt::put(output, *id),
                Data::Particle(particle) => self.particle.write(output, particle)?,
                Data::Particles(particles) => {
                    VarInt::put_length(output, particles.len())?;
                    particles.iter().try_for_each(|it| self.particle.write(output, it))?;
                }
                Data::Text(text) => match usize::try_from(data.kind).ok().and_then(|it| self.kinds.get(it)) {
                    Some(Kind::OptionalText) => TRUSTED_OPTIONAL_TAG.write(output, text)?,
                    _ => TRUSTED_TAG.write(output, text)?,
                },
            }
        }
        output.push(END);
        Ok(())
    }
}
