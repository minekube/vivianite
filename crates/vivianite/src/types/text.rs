use super::{Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

boxed!(String, Option<String>);

/// Text with the length of its bytes. What is no UTF-8 is replaced, as Java does.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/StringType.java
#[derive(Debug, Clone, Copy)]
pub struct Text {
    /// The number of UTF-16 units
    max: usize,
}

impl Text {
    pub const MAX: Self = Self::with_max(32_767);

    pub const fn with_max(max: usize) -> Self {
        Self { max }
    }

    fn check(&self, text: &str) -> Result<(), Error> {
        // No character has more units than bytes, so it only has to be counted if it is long
        if text.len() > self.max && text.encode_utf16().count() > self.max {
            return Err(ErrorKind::Limit("a text").into());
        }
        Ok(())
    }
}

impl Type for Text {
    type Value = String;

    fn read(&self, input: &mut Input<'_>) -> Result<String, Error> {
        let length = VarInt::get_length(input)?;
        if length > self.max * 3 {
            return Err(ErrorKind::Limit("a text").into());
        }
        let text = String::from_utf8_lossy(input.take(length)?).into_owned();
        self.check(&text)?;
        Ok(text)
    }

    fn write(&self, output: &mut Vec<u8>, value: &String) -> Result<(), Error> {
        self.check(value)?;
        VarInt::put_length(output, value.len())?;
        output.extend_from_slice(value.as_bytes());
        Ok(())
    }
}
