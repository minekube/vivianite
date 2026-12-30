use super::Type;
use crate::value::boxed;
use crate::{Error, Input};

boxed!(u128, Option<u128>, Vec<u128>);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/UUIDType.java
#[derive(Debug, Clone, Copy)]
pub struct Uuid;

impl Type for Uuid {
    type Value = u128;

    fn read(&self, input: &mut Input<'_>) -> Result<u128, Error> {
        Ok(input.u128()?)
    }

    fn write(&self, output: &mut Vec<u8>, value: &u128) -> Result<(), Error> {
        output.extend_from_slice(&value.to_be_bytes());
        Ok(())
    }
}
