use super::{Holder, Text, Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};
use vivianite_nbt::{Compound, Limiter, Tag};

boxed!(
    Holder<Option<Compound>>,
    Option<Tag>,
    Option<Option<Tag>>,
    Option<Compound>,
    Option<Option<Compound>>,
    RegistryEntry,
    Vec<RegistryEntry>,
    Tag,
    Vec<Tag>
);

/// What a server may send as text or as data of a block has no limit in size, everything else has one
fn limiter(is_trusted: bool) -> Limiter {
    if is_trusted { Limiter::new(i32::MAX) } else { Limiter::default() }
}

/// Any tag without a name. `None` is `null` in Java, one byte that is 0.
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/TagType.java
#[derive(Debug, Clone, Copy)]
pub struct AnyTag {
    pub is_trusted: bool,
}

impl Type for AnyTag {
    type Value = Option<Tag>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Tag>, Error> {
        Ok(Tag::read(input, &mut limiter(self.is_trusted))?)
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Tag>) -> Result<(), Error> {
        match value {
            Some(tag) => tag.write(output)?,
            None => output.push(0),
        }
        Ok(())
    }
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/CompoundTagType.java
#[derive(Debug, Clone, Copy)]
pub struct CompoundTag {
    pub is_trusted: bool,
    /// As it was before 1.20.2: with a name that nobody looks at
    pub has_name: bool,
}

impl Type for CompoundTag {
    type Value = Option<Compound>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Compound>, Error> {
        Ok(Compound::read_root(input, &mut limiter(self.is_trusted), self.has_name)?)
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Compound>) -> Result<(), Error> {
        match value {
            Some(tag) => tag.write_root(output, self.has_name)?,
            None => output.push(0),
        }
        Ok(())
    }
}

/// A boolean first, that says if there is a compound
#[derive(Debug, Clone, Copy)]
pub struct OptionalCompoundTag(pub CompoundTag);

impl Type for OptionalCompoundTag {
    type Value = Option<Compound>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Compound>, Error> {
        if input.i8()? != 0 { self.0.read(input) } else { Ok(None) }
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Compound>) -> Result<(), Error> {
        output.push(value.is_some().into());
        if value.is_some() { self.0.write(output, value) } else { Ok(()) }
    }
}

/// A boolean first, that says if there is a tag. Java can't tell an end tag from none.
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/TagType.java
#[derive(Debug, Clone, Copy)]
pub struct OptionalTag(pub AnyTag);

impl Type for OptionalTag {
    type Value = Option<Tag>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Tag>, Error> {
        if input.i8()? != 0 { self.0.read(input) } else { Ok(None) }
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Tag>) -> Result<(), Error> {
        output.push(value.is_some().into());
        if value.is_some() { self.0.write(output, value) } else { Ok(()) }
    }
}

/// A tag behind the number of its bytes. What is left of them is skipped.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/LengthPrefixedTagType.java
#[derive(Debug, Clone, Copy)]
pub struct LengthPrefixedTag {
    pub max_length: usize,
}

const LONG_TAG: ErrorKind = ErrorKind::Limit("the length of a tag");

impl Type for LengthPrefixedTag {
    type Value = Option<Tag>;

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Tag>, Error> {
        let length = usize::try_from(VarInt::get(input)?).ok().filter(|it| *it <= self.max_length).ok_or(LONG_TAG)?;
        input.part(length, |input| AnyTag { is_trusted: false }.read(input))
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Tag>) -> Result<(), Error> {
        let mut bytes = Vec::new();
        AnyTag { is_trusted: false }.write(&mut bytes, value)?;
        let length = i32::try_from(bytes.len()).ok().filter(|_| bytes.len() <= self.max_length).ok_or(LONG_TAG)?;
        VarInt::put(output, length);
        output.extend(bytes);
        Ok(())
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/CompoundTagHolderType.java
#[derive(Debug, Clone, Copy)]
pub struct CompoundTagHolder;

impl Type for CompoundTagHolder {
    type Value = Holder<Option<Compound>>;

    fn read(&self, input: &mut Input<'_>) -> Result<Self::Value, Error> {
        Holder::read(input, |input| CompoundTag { is_trusted: true, has_name: false }.read(input))
    }

    fn write(&self, output: &mut Vec<u8>, value: &Self::Value) -> Result<(), Error> {
        value.write(output, |output, it| CompoundTag { is_trusted: true, has_name: false }.write(output, it))
    }
}

/// Something that the server tells the client about, such as a biome
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/RegistryEntry.java
#[derive(Debug, Clone, PartialEq)]
pub struct RegistryEntry {
    pub key: String,
    /// `None` if the client knows it anyway
    pub tag: Option<Tag>,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/RegistryEntryType.java
#[derive(Debug, Clone, Copy)]
pub struct Entry;

impl Type for Entry {
    type Value = RegistryEntry;

    fn read(&self, input: &mut Input<'_>) -> Result<RegistryEntry, Error> {
        Ok(RegistryEntry { key: Text::MAX.read(input)?, tag: OptionalTag(AnyTag { is_trusted: false }).read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &RegistryEntry) -> Result<(), Error> {
        Text::MAX.write(output, &value.key)?;
        OptionalTag(AnyTag { is_trusted: false }).write(output, &value.tag)
    }
}
