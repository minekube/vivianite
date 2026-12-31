//! What the client is told about an entity besides its place

use crate::item::components::COMPOUND;
use crate::item::shape::{Copying, Nbt, Shape};
use crate::item::{Item, ItemType};
use crate::json::Json;
use crate::nbt::Tag;
use crate::particle::{Particle, ParticleType};
use crate::types::{
    BLOCK_POSITION1_8, BLOCK_POSITION1_14, COMPONENT, COMPOUND_TAG, NAMED_COMPOUND_TAG, OPTIONAL_COMPONENT, OPTIONAL_POSITION_1_14,
    OPTIONAL_POSITION1_8, TRUSTED_OPTIONAL_TAG, TRUSTED_TAG, Text, Type, VarInt, VarLong,
};
use crate::value::boxed;
use crate::version_types::VersionTypes;
use crate::{Error, ErrorKind, Input};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/entitydata/EntityData.java
#[derive(Debug, Clone)]
pub(crate) struct EntityData {
    pub(crate) index: i32,
    pub(crate) kind: i32,
    /// The version whose types it has, or nothing if a step has given it those of the version after. Nobody rewrites the data of an entity
    /// that isn't known.
    pub(crate) of: Option<&'static VersionTypes>,
    pub(crate) value: Data,
}

#[derive(Debug, Clone)]
pub(crate) enum Data {
    /// As it is written, with what it was read as. Nobody has asked for it.
    Bytes(Kind, Vec<u8>),
    Item(Item),
    BlockState(i32),
    /// 0 is nothing, and each number stands after it
    OptionalVarInt(i32),
    /// With 0 for no block at all
    OptionalBlockState(i32),
    Particle(Particle),
    Particles(Vec<Particle>),
    Text(Option<Tag>),
    /// A text before 1.20.3
    Json(Option<Json>),
}

boxed!(Vec<EntityData>);

/// The type of a value
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// So many bytes
    Fixed(usize),
    VarInt,
    OptionalVarInt,
    VarInts(usize),
    VarLong,
    Boolean,
    String,
    Text,
    OptionalText,
    Json,
    OptionalJson,
    Item,
    BlockState,
    OptionalBlockState,
    Particle,
    Particles,
    /// A boolean says whether so many bytes follow
    Optional(usize),
    OptionalGlobalPosition,
    /// A position of a block before 1.14. It is kept as one since then, as `Fixed(8)` and `Optional(8)`.
    Position1_8,
    OptionalPosition1_8,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/PaintingVariant.java
    Painting,
    /// It has neither a title nor an author
    Painting1_21,
    /// A tag as it was before 1.20.2. It is kept without its name, as [COMPOUND].
    NamedCompound,
    Shape(&'static Shape),
}

impl Kind {
    /// Whether a value of it would have the same class in Java, `EntityData.checkValue`. What holds an id or the thing itself is one class
    /// there, and other shapes and the two kinds of three numbers never come into the place of each other.
    pub(crate) fn fits(self, value: &Data) -> bool {
        let is_compound = |shape: &Shape| matches!(shape, Shape::Nbt(Nbt::Compound));
        let kind = match self {
            Kind::NamedCompound => Kind::Shape(&COMPOUND),
            Kind::Position1_8 => Kind::Fixed(8),
            Kind::OptionalPosition1_8 => Kind::Optional(8),
            kind => kind,
        };
        match (kind, value) {
            (Kind::VarInt | Kind::OptionalVarInt | Kind::BlockState | Kind::OptionalBlockState, value) => {
                matches!(value, Data::Bytes(Kind::VarInt, _) | Data::OptionalVarInt(_) | Data::BlockState(_) | Data::OptionalBlockState(_))
            }
            (Kind::Text | Kind::OptionalText, value) => match value {
                Data::Text(_) => true,
                Data::Bytes(Kind::Shape(shape), _) => is_compound(shape),
                _ => false,
            },
            (Kind::Shape(shape), Data::Text(Some(Tag::Compound(_)))) => is_compound(shape),
            (Kind::Json | Kind::OptionalJson, value) => matches!(value, Data::Json(_)),
            (Kind::Item, Data::Item(_)) | (Kind::Particle, Data::Particle(_)) | (Kind::Particles, Data::Particles(_)) => true,
            (Kind::Fixed(8) | Kind::Optional(8), Data::Bytes(Kind::Fixed(8) | Kind::Optional(8), _)) => true,
            (Kind::Fixed(one), Data::Bytes(Kind::Fixed(other), _)) | (Kind::Optional(one), Data::Bytes(Kind::Optional(other), _)) => {
                one == *other
            }
            (Kind::Shape(one), Data::Bytes(Kind::Shape(other), _)) => is_compound(one) == is_compound(other),
            (Kind::Shape(shape), Data::Bytes(Kind::Painting | Kind::Painting1_21, _)) => !is_compound(shape),
            (Kind::Painting | Kind::Painting1_21, Data::Bytes(Kind::Shape(shape), _)) => !is_compound(shape),
            (Kind::Painting | Kind::Painting1_21, Data::Bytes(Kind::Painting | Kind::Painting1_21, _)) => true,
            (one, Data::Bytes(other, _)) => std::mem::discriminant(&one) == std::mem::discriminant(other),
            _ => false,
        }
    }
}

impl Kind {
    fn can_be_nothing(self) -> bool {
        match self {
            Kind::OptionalVarInt | Kind::OptionalText | Kind::OptionalJson | Kind::OptionalBlockState | Kind::NamedCompound => true,
            Kind::Optional(_) | Kind::OptionalPosition1_8 | Kind::OptionalGlobalPosition => true,
            Kind::Shape(shape) => matches!(shape, Shape::Nbt(_)),
            _ => false,
        }
    }
}

impl Data {
    /// Whether both have the same class in Java. `java::set_nothing` goes with everything.
    pub(crate) fn has_class_of(&self, other: &Data) -> bool {
        match self {
            Data::Bytes(Kind::Optional(0), _) => true,
            Data::Bytes(kind, _) => kind.fits(other),
            Data::BlockState(_) | Data::OptionalVarInt(_) | Data::OptionalBlockState(_) => Kind::VarInt.fits(other),
            Data::Text(_) => Kind::Text.fits(other),
            Data::Json(_) => Kind::Json.fits(other),
            Data::Item(_) => Kind::Item.fits(other),
            Data::Particle(_) => Kind::Particle.fits(other),
            Data::Particles(_) => Kind::Particles.fits(other),
        }
    }
}

impl std::fmt::Debug for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kind")
    }
}

/// All data that are sent at once
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/EntityDataType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/EntityDataListType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/ModernEntityDataType.java
#[derive(Clone, Copy)]
pub(crate) struct EntityDataType {
    pub(crate) item: ItemType,
    pub(crate) particle: ParticleType,
    pub(crate) kinds: &'static [Kind],
    /// Where it stands itself
    pub(crate) version: &'static VersionTypes,
    /// Before 1.9 the kind and the index were in one byte
    pub(crate) is_in_one_byte: bool,
    /// A client before 1.8 always gets something
    pub(crate) is_never_empty: bool,
}

const END: u8 = 255;
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/EntityDataType1_8.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/entitydata/OldEntityDataType.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/entitydata/EntityDataType.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/entitydata/EntityDataListType.java
const OLD_END: u8 = 127;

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
            Kind::Json => return COMPONENT.read(input).map(|it| Data::Json(Some(it))),
            Kind::OptionalJson => return OPTIONAL_COMPONENT.read(input).map(Data::Json),
            Kind::Item => return self.item.read(input).map(Data::Item),
            Kind::OptionalVarInt => return VarInt::get(input).map(Data::OptionalVarInt),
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
            Kind::Painting | Kind::Painting1_21 => {
                let id = VarInt::get(input)?;
                // One less than it, which the smallest number has too
                if id.wrapping_sub(1) < -1 {
                    return Err(ErrorKind::Malformed("an id").into());
                }
                VarInt::put(&mut bytes, id);
                if id == 0 {
                    for _ in 0..2 {
                        VarInt::put(&mut bytes, VarInt::get(input)?); // Width and height
                    }
                    Text::MAX.write(&mut bytes, &Text::MAX.read(input)?)?; // Texture
                    let texts = if matches!(kind, Kind::Painting) { 2 } else { 0 };
                    for _ in 0..texts {
                        TRUSTED_OPTIONAL_TAG.write(&mut bytes, &TRUSTED_OPTIONAL_TAG.read(input)?)?; // Title and author
                    }
                }
            }
            Kind::Position1_8 => {
                BLOCK_POSITION1_14.write(&mut bytes, &BLOCK_POSITION1_8.read(input)?)?;
                return Ok(Data::Bytes(Kind::Fixed(8), bytes));
            }
            Kind::OptionalPosition1_8 => {
                OPTIONAL_POSITION_1_14.write(&mut bytes, &OPTIONAL_POSITION1_8.read(input)?)?;
                return Ok(Data::Bytes(Kind::Optional(8), bytes));
            }
            Kind::NamedCompound => {
                COMPOUND_TAG.write(&mut bytes, &NAMED_COMPOUND_TAG.read(input)?)?;
                return Ok(Data::Bytes(Kind::Shape(&COMPOUND), bytes));
            }
            Kind::Shape(shape) => {
                shape.copy(input, &mut bytes, &Copying { components: self.item.1, rewriting: None, texts: None, context: None })?
            }
        }
        Ok(Data::Bytes(kind, bytes))
    }
}

impl Type for EntityDataType {
    type Value = Vec<EntityData>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<EntityData>, Error> {
        let mut all = Vec::new();
        loop {
            let index = input.u8()?;
            if index == if self.is_in_one_byte { OLD_END } else { END } {
                return Ok(all);
            }
            let (index, kind) = if self.is_in_one_byte { (index & 31, (index >> 5).into()) } else { (index, VarInt::get(input)?) };
            let known = usize::try_from(kind).ok().and_then(|it| self.kinds.get(it));
            let value = self.value(*known.ok_or(ErrorKind::Malformed("the type of a value"))?, input)?;
            all.push(EntityData { index: index.into(), kind, of: Some(self.version), value });
        }
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<EntityData>) -> Result<(), Error> {
        for data in value {
            if self.is_in_one_byte {
                output.push((data.kind << 5) as u8 | data.index as u8 & 31);
            } else {
                output.push(data.index as u8);
                VarInt::put(output, data.kind);
            }
            data.of.map_or(self, |it| &it.entity_data).write_value(output, data)?;
        }
        if value.is_empty() && self.is_never_empty {
            output.extend_from_slice(&[0, 0]); // The byte 0 for the first index
        }
        output.push(if self.is_in_one_byte { OLD_END } else { END });
        Ok(())
    }
}

impl EntityDataType {
    fn write_value(&self, output: &mut Vec<u8>, data: &EntityData) -> Result<(), Error> {
        let kind = usize::try_from(data.kind).ok().and_then(|it| self.kinds.get(it));
        match &data.value {
            // One of its own has the texts, or none
            Data::Bytes(Kind::Painting1_21, bytes) if matches!(kind, Some(Kind::Painting)) => {
                output.extend_from_slice(bytes);
                if bytes.first() == Some(&0) {
                    output.extend_from_slice(&[0, 0]);
                }
            }
            Data::Bytes(Kind::Painting, bytes) if matches!(kind, Some(Kind::Painting1_21)) => {
                if let Data::Bytes(_, bytes) = self.value(Kind::Painting1_21, &mut Input::new(bytes, 0))? {
                    output.extend_from_slice(&bytes);
                }
            }
            Data::Bytes(_, bytes) if matches!(kind, Some(Kind::Position1_8)) => {
                BLOCK_POSITION1_8.write(output, &BLOCK_POSITION1_14.read(&mut Input::new(bytes, 0))?)?;
            }
            Data::Bytes(_, bytes) if matches!(kind, Some(Kind::OptionalPosition1_8)) => {
                OPTIONAL_POSITION1_8.write(output, &OPTIONAL_POSITION_1_14.read(&mut Input::new(bytes, 0))?)?;
            }
            // An empty name between the kind and what is inside
            Data::Bytes(_, bytes) if matches!(kind, Some(Kind::NamedCompound)) && bytes.len() > 1 => {
                let (kind, inside) = bytes.split_at(1);
                output.extend_from_slice(kind);
                output.extend_from_slice(&[0, 0]);
                output.extend_from_slice(inside);
            }
            // Not all types can be nothing
            Data::Bytes(Kind::Optional(0), _) if !kind.is_some_and(|it| it.can_be_nothing()) => return Err(crate::java::NULL.into()),
            // A number that was given another type. Only this one can be nothing, and what isn't is one more.
            Data::Bytes(Kind::VarInt, bytes) if matches!(kind, Some(Kind::OptionalVarInt)) => {
                VarInt::put(output, VarInt::get(&mut Input::new(bytes, 0))?.wrapping_add(1));
            }
            Data::BlockState(id) | Data::OptionalBlockState(id) if matches!(kind, Some(Kind::OptionalVarInt)) => {
                VarInt::put(output, id.wrapping_add(1));
            }
            Data::OptionalVarInt(id) if !matches!(kind, Some(Kind::OptionalVarInt)) => {
                if *id == 0 {
                    return Err(ErrorKind::Malformed("a number that isn't there").into());
                }
                VarInt::put(output, id.wrapping_sub(1));
            }
            Data::Bytes(_, bytes) => output.extend_from_slice(bytes),
            Data::Item(item) => self.item.write(output, item)?,
            Data::OptionalVarInt(id) | Data::BlockState(id) | Data::OptionalBlockState(id) => VarInt::put(output, *id),
            Data::Particle(particle) => self.particle.write(output, particle)?,
            Data::Particles(particles) => {
                VarInt::put_length(output, particles.len())?;
                particles.iter().try_for_each(|it| self.particle.write(output, it))?;
            }
            Data::Text(text) => match kind {
                Some(Kind::OptionalText) => TRUSTED_OPTIONAL_TAG.write(output, text)?,
                _ => TRUSTED_TAG.write(output, text)?,
            },
            Data::Json(text) => match (kind, text) {
                (Some(Kind::OptionalJson), text) => OPTIONAL_COMPONENT.write(output, text)?,
                (_, Some(text)) => COMPONENT.write(output, text)?,
                (_, None) => return Err(ErrorKind::Malformed("a text that isn't there").into()),
            },
        }
        Ok(())
    }
}
