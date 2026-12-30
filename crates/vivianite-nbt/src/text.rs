use crate::{Error, Reader};
use std::borrow::Cow;
use std::fmt;

/// A string of Java: any sequence of UTF-16 units, also with half of a surrogate pair, which a `str` can't hold.
///
/// It is stored as UTF-8, where such a half takes three bytes as if it was a character (WTF-8). So text that is valid, which is
/// nearly all of it, is a `str` without conversion.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Text(Box<[u8]>);

impl Text {
    pub fn from_utf16(units: impl IntoIterator<Item = u16>) -> Self {
        let mut builder = Builder::default();
        units.into_iter().for_each(|unit| builder.push(unit));
        builder.finish()
    }

    /// From bytes as [Text::as_bytes] gives them, also of several texts one after another
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        match String::from_utf8(bytes) {
            Ok(text) => text.into(),
            Err(error) => Self::from_utf16(Self(error.into_bytes().into()).units()),
        }
    }

    /// `None` if it has half of a surrogate pair
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }

    /// As Java encodes it to UTF-8: a `?` for half of a surrogate pair
    pub fn to_utf8(&self) -> Cow<'_, str> {
        match self.as_str() {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(char::decode_utf16(self.units()).map(|it| it.unwrap_or('?')).collect()),
        }
    }

    /// The bytes as they are stored
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `String.length()`: the number of UTF-16 units
    pub fn utf16_len(&self) -> usize {
        // Every byte that begins a character is one unit, and four bytes are a pair
        self.0.iter().map(|&byte| usize::from(byte & 0xC0 != 0x80) + usize::from(byte >= 0xF0)).sum()
    }

    /// The UTF-16 units
    pub fn units(&self) -> impl Iterator<Item = u16> + '_ {
        let mut bytes = self.0.iter().map(|&it| u32::from(it));
        let mut low = None;
        std::iter::from_fn(move || {
            if let Some(unit) = low.take() {
                return Some(unit);
            }
            let first = bytes.next()?;
            let mut next = || bytes.next().unwrap_or_default() & 0x3F;
            let point = match first {
                0..0x80 => first,
                0x80..0xE0 => (first & 0x1F) << 6 | next(),
                0xE0..0xF0 => (first & 0x0F) << 12 | next() << 6 | next(),
                _ => (first & 0x07) << 18 | next() << 12 | next() << 6 | next(),
            };
            match point.checked_sub(0x1_0000) {
                None => Some(point as u16),
                Some(pair) => {
                    low = Some(0xDC00 | (pair & 0x3FF) as u16);
                    Some(0xD800 | (pair >> 10) as u16)
                }
            }
        })
    }

    /// `DataInput.readUTF`: the length in bytes as a short, then modified UTF-8
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/io/FastByteBufInputStream.java
    pub fn read_modified(input: &mut Reader<'_>) -> Result<Self, Error> {
        let length = input.u16()?;
        let data = input.take(usize::from(length))?;
        if data.is_ascii() {
            return Ok(Self(data.into()));
        }
        let mut builder = Builder(Vec::with_capacity(data.len()), None);
        let mut bytes = data.iter().map(|&it| u16::from(it));
        while let Some(first) = bytes.next() {
            let mut next = || match bytes.next() {
                Some(byte) if byte & 0xC0 == 0x80 => Ok(byte & 0x3F),
                _ => Err(Error::MalformedText),
            };
            builder.push(match first >> 4 {
                0..8 => first,
                12 | 13 => (first & 0x1F) << 6 | next()?,
                14 => (first & 0x0F) << 12 | next()? << 6 | next()?,
                _ => return Err(Error::MalformedText),
            });
        }
        Ok(builder.finish())
    }

    /// `DataOutput.writeUTF`
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/io/FastByteBufOutputStream.java
    pub fn write_modified(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        // Only the zero and characters outside of the basic plane are written differently
        if !self.0.iter().any(|&byte| byte == 0 || byte >= 0xF0) {
            let length = u16::try_from(self.0.len()).map_err(|_| Error::TextTooLong)?;
            output.extend_from_slice(&length.to_be_bytes());
            output.extend_from_slice(&self.0);
            return Ok(());
        }
        let length = self.0.iter().map(|&byte| if byte == 0 || byte >= 0xF0 { 2 } else { 1 }).sum::<usize>();
        // A pair has 6 bytes instead of 4: one more for its first byte is counted above, one more here
        let length = length + self.0.iter().filter(|&&byte| byte >= 0xF0).count();
        let length = u16::try_from(length).map_err(|_| Error::TextTooLong)?;
        output.extend_from_slice(&length.to_be_bytes());
        for unit in self.units() {
            match unit {
                1..0x80 => output.push(unit as u8),
                0 | 0x80..0x800 => output.extend([0xC0 | (unit >> 6) as u8, 0x80 | (unit & 0x3F) as u8]),
                _ => push_three(output, unit),
            }
        }
        Ok(())
    }
}

fn push_three(output: &mut Vec<u8>, unit: u16) {
    output.extend([0xE0 | (unit >> 12) as u8, 0x80 | (unit >> 6 & 0x3F) as u8, 0x80 | (unit & 0x3F) as u8]);
}

/// Joins surrogate pairs, the second field is a first half that waits for its second
#[derive(Default)]
struct Builder(Vec<u8>, Option<u16>);

impl Builder {
    fn push(&mut self, unit: u16) {
        if let Some(high) = self.1.take() {
            if (0xDC00..0xE000).contains(&unit) {
                let point = 0x1_0000 + (u32::from(high & 0x3FF) << 10 | u32::from(unit & 0x3FF));
                self.push_char(char::from_u32(point).unwrap_or(char::REPLACEMENT_CHARACTER));
                return;
            }
            push_three(&mut self.0, high);
        }
        match char::from_u32(u32::from(unit)) {
            Some(char) => self.push_char(char),
            None if unit < 0xDC00 => self.1 = Some(unit),
            None => push_three(&mut self.0, unit),
        }
    }

    fn push_char(&mut self, char: char) {
        self.0.extend_from_slice(char.encode_utf8(&mut [0; 4]).as_bytes());
    }

    fn finish(mut self) -> Text {
        if let Some(high) = self.1 {
            push_three(&mut self.0, high);
        }
        Text(self.0.into())
    }
}

impl From<&str> for Text {
    fn from(value: &str) -> Self {
        Self(value.as_bytes().into())
    }
}

impl From<std::borrow::Cow<'_, str>> for Text {
    fn from(value: std::borrow::Cow<'_, str>) -> Self {
        Self(value.as_bytes().into())
    }
}

impl From<&&str> for Text {
    fn from(value: &&str) -> Self {
        Self::from(*value)
    }
}

impl From<&String> for Text {
    fn from(value: &String) -> Self {
        Self(value.as_bytes().into())
    }
}

impl From<String> for Text {
    fn from(value: String) -> Self {
        Self(value.into_bytes().into())
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        *self.0 == *other.as_bytes()
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self == *other
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&String::from_utf16_lossy(&self.units().collect::<Vec<_>>()), f)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_utf8())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Result<Text, Error> {
        let mut data = (bytes.len() as u16).to_be_bytes().to_vec();
        data.extend_from_slice(bytes);
        Text::read_modified(&mut Reader::new(&data))
    }

    fn write(text: &Text) -> Vec<u8> {
        let mut output = Vec::new();
        text.write_modified(&mut output).unwrap();
        assert_eq!(usize::from(u16::from_be_bytes([output[0], output[1]])), output.len() - 2);
        output.split_off(2)
    }

    #[test]
    fn every_unit_is_kept() {
        for unit in 0..=u16::MAX {
            let text = Text::from_utf16([u16::from(b'a'), unit, u16::from(b'b')]);
            assert_eq!(text.units().collect::<Vec<_>>(), [97, unit, 98]);
            assert_eq!(text.utf16_len(), 3);
            assert_eq!(read(&write(&text)), Ok(text));
        }
    }

    #[test]
    fn pairs_are_one_character() {
        let text = read(&[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]).unwrap();
        assert_eq!(text, "\u{1F600}");
        assert_eq!(text.utf16_len(), 2);
        assert_eq!(write(&text), [0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);
    }

    #[test]
    fn half_pairs_are_question_marks_outside_of_nbt() {
        assert_eq!(Text::from_utf16([0xD83D, 0xD83D, 0xDE00, 0xDE00]).to_utf8(), "?\u{1F600}?");
    }

    #[test]
    fn zero_is_written_with_two_bytes() {
        assert_eq!(write(&read(&[0]).unwrap()), [0xC0, 0x80]);
    }

    #[test]
    fn malformed() {
        for bytes in [&[0x80][..], &[0xF0, 0x9F, 0x98, 0x80], &[0xC3], &[0xC3, 0x41], &[0xE2, 0x82]] {
            assert_eq!(read(bytes), Err(Error::MalformedText));
        }
    }

    #[test]
    fn length_is_limited() {
        assert_eq!(Text::from("a".repeat(65_536)).write_modified(&mut Vec::new()), Err(Error::TextTooLong));
        assert_eq!(Text::from("\0".repeat(32_768)).write_modified(&mut Vec::new()), Err(Error::TextTooLong));
    }
}
