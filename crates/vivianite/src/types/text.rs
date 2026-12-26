use super::{Type, VarInt};
use crate::json::Json;
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

boxed!(String, Option<String>, Json, Option<Json>);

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

/// `new String(bytes, UTF_8)`. Where the bytes are no UTF-8, Java puts in other numbers of U+FFFD than Rust.
fn decode(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.into();
    }
    let mut text = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        let (length, is_valid) = first_character(rest);
        let (character, after) = rest.split_at(length.min(rest.len()));
        match std::str::from_utf8(character) {
            Ok(character) if is_valid => text.push_str(character),
            _ => text.push(char::REPLACEMENT_CHARACTER),
        }
        rest = after;
    }
    text
}

/// How many bytes Java takes for the next character, and whether it is one
fn first_character(bytes: &[u8]) -> (usize, bool) {
    let goes_on = |it: u8| it & 0xC0 == 0x80;
    let all = bytes.len();
    match *bytes {
        [0..0x80, ..] => (1, true),
        [0xC2..=0xDF, second, ..] => {
            if goes_on(second) {
                (2, true)
            } else {
                (1, false)
            }
        }
        [0xC2..=0xDF] => (all, false),
        [first @ 0xE0..=0xEF, second, ref rest @ ..] => {
            let is_second_wrong = !goes_on(second) || first == 0xE0 && second < 0xA0;
            match rest.first() {
                _ if is_second_wrong => (1, false),
                None => (all, false),
                Some(&third) if !goes_on(third) => (2, false),
                // Halves of surrogate pairs
                Some(_) => (3, first != 0xED || second < 0xA0),
            }
        }
        [0xE0..=0xEF] => (all, false),
        [0xF5..=0xF7, ..] => (1, false),
        [first @ 0xF0..=0xF4, second, ref rest @ ..] => {
            let is_second_wrong = !goes_on(second) || first == 0xF0 && second < 0x90 || first == 0xF4 && second >= 0x90;
            match *rest {
                _ if is_second_wrong => (1, false),
                [] => (all, false),
                [third, ..] if !goes_on(third) => (2, false),
                [_] => (all, false),
                [_, fourth, ..] if !goes_on(fourth) => (3, false),
                [_, _, ..] => (4, true),
            }
        }
        [0xF0..=0xF4] => (all, false),
        _ => (1, false),
    }
}

impl Type for Text {
    type Value = String;

    fn read(&self, input: &mut Input<'_>) -> Result<String, Error> {
        let length = VarInt::get_length(input)?;
        if length > self.max * 3 {
            return Err(ErrorKind::Limit("a text").into());
        }
        let text = decode(input.take(length)?);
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

/// Texts to show, as JSON. They were everywhere before 1.20.3, and in a refused login they still are.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/ComponentType.java
#[derive(Debug, Clone, Copy)]
pub struct Component;

impl Component {
    const TEXT: Text = Text::with_max(262_144);
}

impl Type for Component {
    type Value = Json;

    fn read(&self, input: &mut Input<'_>) -> Result<Json, Error> {
        Json::parse(&Self::TEXT.read(input)?)
    }

    fn write(&self, output: &mut Vec<u8>, value: &Json) -> Result<(), Error> {
        let mut text = String::new();
        value.write(&mut text);
        Self::TEXT.write(output, &text)
    }
}
