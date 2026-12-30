use super::{Text, Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

/// Things of a registry: those with a tag, or each by its id
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/HolderSet.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/HolderSetImpl.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HolderSet {
    Tag(String),
    Ids(Vec<i32>),
}

boxed!(HolderSet, Option<HolderSet>);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/HolderSetType.java
#[derive(Debug, Clone, Copy)]
pub struct Holders;

impl Type for Holders {
    type Value = HolderSet;

    fn read(&self, input: &mut Input<'_>) -> Result<HolderSet, Error> {
        // One more than the number of ids, and 0 for the name of a tag
        let Some(length) = VarInt::get_length(input)?.checked_sub(1) else { return Text::MAX.read(input).map(HolderSet::Tag) };
        if length > input.remaining() {
            return Err(ErrorKind::Limit("an array of numbers").into());
        }
        (0..length).map(|_| VarInt::get(input)).collect::<Result<_, _>>().map(HolderSet::Ids)
    }

    fn write(&self, output: &mut Vec<u8>, value: &HolderSet) -> Result<(), Error> {
        match value {
            HolderSet::Tag(name) => {
                output.push(0);
                Text::MAX.write(output, name)
            }
            HolderSet::Ids(ids) => {
                VarInt::put_length(output, ids.len() + 1)?;
                ids.iter().for_each(|&it| VarInt::put(output, it));
                Ok(())
            }
        }
    }
}
