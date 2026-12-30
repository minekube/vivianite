use super::{Type, VarInt};
use crate::types::Text;
use crate::value::{Stored, boxed};
use crate::{Error, ErrorKind, Input};

/// The id of something in a registry, or the thing itself
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/Holder.java
#[derive(Debug, Clone, PartialEq)]
pub enum Holder<T> {
    Id(i32),
    Direct(T),
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/HolderType.java
impl<T> Holder<T> {
    pub(crate) fn read(input: &mut Input<'_>, direct: impl FnOnce(&mut Input<'_>) -> Result<T, Error>) -> Result<Self, Error> {
        match VarInt::get(input)?.wrapping_sub(1) {
            -1 => direct(input).map(Holder::Direct),
            id if id >= 0 => Ok(Holder::Id(id)),
            _ => Err(ErrorKind::Malformed("an id").into()),
        }
    }

    pub(crate) fn write(&self, output: &mut Vec<u8>, direct: impl FnOnce(&mut Vec<u8>, &T) -> Result<(), Error>) -> Result<(), Error> {
        match self {
            Holder::Id(id) => VarInt::put(output, id.wrapping_add(1)),
            Holder::Direct(value) => {
                output.push(0);
                direct(output, value)?;
            }
        }
        Ok(())
    }
}

/// [Holder] of what a type reads
#[derive(Debug, Clone, Copy)]
pub struct HolderOf<T>(pub T);

impl<T: Type> Type for HolderOf<T>
where
    Holder<T::Value>: Stored,
{
    type Value = Holder<T::Value>;

    fn read(&self, input: &mut Input<'_>) -> Result<Self::Value, Error> {
        Holder::read(input, |input| self.0.read(input))
    }

    fn write(&self, output: &mut Vec<u8>, value: &Self::Value) -> Result<(), Error> {
        value.write(output, |output, it| self.0.write(output, it))
    }
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/SoundEvent.java
#[derive(Debug, Clone, PartialEq)]
pub struct SoundEvent {
    pub identifier: String,
    pub fixed_range: Option<f32>,
}

boxed!(Holder<SoundEvent>, Option<Holder<SoundEvent>>, ProfileProperty, Vec<ProfileProperty>);

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/SoundEventType.java
#[derive(Debug, Clone, Copy)]
pub struct Sound;

impl Type for Sound {
    type Value = Holder<SoundEvent>;

    fn read(&self, input: &mut Input<'_>) -> Result<Holder<SoundEvent>, Error> {
        Holder::read(input, |input| {
            let identifier = Text::MAX.read(input)?;
            let fixed_range = if input.i8()? != 0 { Some(input.f32()?) } else { None };
            Ok(SoundEvent { identifier, fixed_range })
        })
    }

    fn write(&self, output: &mut Vec<u8>, value: &Holder<SoundEvent>) -> Result<(), Error> {
        value.write(output, |output, sound| {
            Text::MAX.write(output, &sound.identifier)?;
            output.push(sound.fixed_range.is_some().into());
            output.extend(sound.fixed_range.into_iter().flat_map(f32::to_be_bytes));
            Ok(())
        })
    }
}

/// A property of a player's profile, such as the skin
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/GameProfile.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ProfilePropertyType.java
#[derive(Debug, Clone, Copy)]
pub struct Property;

impl Type for Property {
    type Value = ProfileProperty;

    fn read(&self, input: &mut Input<'_>) -> Result<ProfileProperty, Error> {
        let name = Text::MAX.read(input)?;
        let value = Text::MAX.read(input)?;
        let signature = if input.i8()? != 0 { Some(Text::MAX.read(input)?) } else { None };
        Ok(ProfileProperty { name, value, signature })
    }

    fn write(&self, output: &mut Vec<u8>, value: &ProfileProperty) -> Result<(), Error> {
        Text::MAX.write(output, &value.name)?;
        Text::MAX.write(output, &value.value)?;
        output.push(value.signature.is_some().into());
        value.signature.as_ref().map_or(Ok(()), |it| Text::MAX.write(output, it))
    }
}
