use super::Type;
use crate::value::Stored;
use crate::{Error, Input};

crate::value::boxed!(Option<bool>, Option<f32>, Option<i64>);

/// A boolean first, that says if there is a value
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/OptionalType.java
#[derive(Debug, Clone, Copy)]
pub struct Optional<T>(pub T);

impl<T: Type> Type for Optional<T>
where
    Option<T::Value>: Stored,
{
    type Value = Option<T::Value>;

    fn read(&self, input: &mut Input<'_>) -> Result<Self::Value, Error> {
        if input.i8()? != 0 { self.0.read(input).map(Some) } else { Ok(None) }
    }

    fn write(&self, output: &mut Vec<u8>, value: &Self::Value) -> Result<(), Error> {
        output.push(value.is_some().into());
        value.as_ref().map_or(Ok(()), |it| self.0.write(output, it))
    }
}
