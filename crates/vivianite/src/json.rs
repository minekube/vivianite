//! JSON as Gson reads and writes it, which Via uses. Gson takes much that is no JSON, and what it makes of it is what the client gets.

use crate::nbt::Text;
use crate::{Error, ErrorKind};
use std::borrow::Cow;

/// How many arrays and objects can be in each other, `JsonReader.DEFAULT_NESTING_LIMIT`
const MAX_DEPTH: usize = 255;
/// Longer ones are texts, as they don't fit into the buffer of Gson
const MAX_NUMBER: usize = 1023;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// As it was written
    Number(Box<str>),
    Text(Text),
    Array(Vec<Json>),
    Object(Object),
}

/// The names are there only once, in the order in which each came first
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Object(Vec<(Text, Json)>);

impl Object {
    /// The last value of a name counts, at the place of the first one
    fn new(mut entries: Vec<(Text, Json)>) -> Self {
        let mut order = (0..entries.len()).collect::<Vec<_>>();
        let name = |place: &usize| entries.get(*place).map(|it| &it.0);
        order.sort_by(|a, b| name(a).cmp(&name(b)));
        let twice =
            order.windows(2).filter_map(|it| <[usize; 2]>::try_from(it).ok()).filter(|[a, b]| name(a) == name(b)).collect::<Vec<_>>();
        if twice.is_empty() {
            return Self(entries);
        }
        let mut is_removed = vec![false; entries.len()];
        for [first, second] in twice.into_iter().rev() {
            if let Ok([(_, first), (_, second)]) = entries.get_disjoint_mut([first, second]) {
                *first = std::mem::replace(second, Json::Null);
            }
            if let Some(it) = is_removed.get_mut(second) {
                *it = true;
            }
        }
        let mut is_removed = is_removed.into_iter();
        entries.retain(|_| is_removed.next() != Some(true));
        Self(entries)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Json> {
        self.0.iter_mut().find(|it| it.0.as_bytes() == name.as_bytes()).map(|it| &mut it.1)
    }

    /// At the place of the value that was there, or at the end
    pub fn put(&mut self, name: &str, value: Json) {
        match self.get_mut(name) {
            Some(old) => *old = value,
            None => self.0.push((name.into(), value)),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.0.retain(|it| it.0.as_bytes() != name.as_bytes());
    }
}

impl Json {
    /// `JsonParser.parseString`, which doesn't look at what comes after a null
    pub fn parse(text: &str) -> Result<Self, Error> {
        match Self::parse_first(text)? {
            None | Some((Self::Null, _)) => Ok(Self::Null),
            Some((json, true)) => Ok(json),
            Some((_, false)) => Err(malformed()),
        }
    }

    /// `Gson.fromJson`, `None` if there is nothing
    pub fn parse_all(text: &str) -> Result<Option<Self>, Error> {
        match Self::parse_first(text)? {
            None => Ok(None),
            Some((json, true)) => Ok(Some(json)),
            Some((_, false)) => Err(malformed()),
        }
    }

    /// And whether it is all. In front of it there can be comments, after it only spaces.
    fn parse_first(text: &str) -> Result<Option<(Self, bool)>, Error> {
        let mut parser = Parser { text, position: 0 };
        parser.skip("\u{FEFF}");
        let Some(mut first) = parser.next()? else { return Ok(None) };
        parser.position -= 1;
        if parser.skip(")]}'\n") {
            let Some(next) = parser.next()? else { return Ok(None) };
            first = next;
        } else {
            parser.position += 1;
        }
        let value = parser.value(first, 0)?;
        let is_all = parser.rest().iter().all(|it| b" \r\t\n".contains(it));
        Ok(Some((value, is_all)))
    }

    /// `getAsLong`: an array with one value is that value. `None` where Java throws an exception.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            // Java would also take digits of other scripts
            Self::Text(it) => it.as_str()?.parse().ok(),
            Self::Number(it) => it.parse().ok().or_else(|| low_bits(it)),
            Self::Array(all) => match all.as_slice() {
                [only] => only.as_i64(),
                _ => None,
            },
            _ => None,
        }
    }

    /// `getAsString` of everything that has one
    pub fn as_text(&self) -> Option<Cow<'_, str>> {
        match self {
            Self::Bool(it) => Some(if *it { "true" } else { "false" }.into()),
            Self::Number(it) => Some(Cow::Borrowed(it)),
            Self::Text(it) => Some(it.to_utf8()),
            Self::Null | Self::Array(_) | Self::Object(_) => None,
        }
    }

    /// `JsonElement.toString`
    pub fn write(&self, output: &mut String) {
        self.write_as(output, false);
    }

    /// `Gson.toJson`, which writes some signs so that they mean nothing in HTML, and leaves out nulls in objects
    pub fn write_for_html(&self, output: &mut String) {
        self.write_as(output, true);
    }

    fn write_as(&self, output: &mut String, is_for_html: bool) {
        match self {
            Self::Null => output.push_str("null"),
            Self::Bool(_) | Self::Number(_) => output.push_str(&self.as_text().unwrap_or_default()),
            Self::Text(it) => write_text(output, it, is_for_html),
            Self::Array(all) => {
                output.push('[');
                for (index, value) in all.iter().enumerate() {
                    if index > 0 {
                        output.push(',');
                    }
                    value.write_as(output, is_for_html);
                }
                output.push(']');
            }
            Self::Object(all) => {
                output.push('{');
                let shown = all.0.iter().filter(|it| !is_for_html || it.1 != Self::Null);
                for (index, (name, value)) in shown.enumerate() {
                    if index > 0 {
                        output.push(',');
                    }
                    write_text(output, name, is_for_html);
                    output.push(':');
                    value.write_as(output, is_for_html);
                }
                output.push('}');
            }
        }
    }
}

/// `BigDecimal.longValue` of a number: the last 64 bits of what stands before the point. Gson takes no exponent of 10,000 or more.
fn low_bits(number: &str) -> Option<i64> {
    const MAX_SCALE: i64 = 10_000;
    let (digits, exponent) = number.split_once(['e', 'E']).unwrap_or((number, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let shift = exponent.parse::<i64>().ok()?.checked_sub(fraction.len() as i64)?;
    if shift.abs() >= MAX_SCALE {
        return None;
    }
    let digits = whole.bytes().chain(fraction.bytes()).filter(u8::is_ascii_digit);
    let count = digits.clone().count().saturating_sub(shift.min(0).unsigned_abs() as usize);
    let zeros = std::iter::repeat_n(b'0', shift.max(0) as usize);
    let value = digits.take(count).chain(zeros).fold(0_i64, |value, digit| value.wrapping_mul(10).wrapping_add(i64::from(digit - b'0')));
    Some(if number.starts_with('-') { value.wrapping_neg() } else { value })
}

fn write_text(output: &mut String, text: &Text, is_for_html: bool) {
    output.push('"');
    for char in text.to_utf8().chars() {
        match char {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\t' => output.push_str("\\t"),
            '\u{8}' => output.push_str("\\b"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\u{C}' => output.push_str("\\f"),
            '<' | '>' | '&' | '=' | '\'' if is_for_html => output.push_str(&format!("\\u{:04x}", u32::from(char))),
            '\0'..='\u{1F}' | '\u{2028}' | '\u{2029}' => output.push_str(&format!("\\u{:04x}", u32::from(char))),
            _ => output.push(char),
        }
    }
    output.push('"');
}

fn malformed() -> Error {
    ErrorKind::Malformed("JSON").into()
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a [u8] {
        self.text.as_bytes().get(self.position..).unwrap_or_default()
    }

    fn skip(&mut self, what: &str) -> bool {
        let is_there = self.rest().starts_with(what.as_bytes());
        if is_there {
            self.position += what.len();
        }
        is_there
    }

    fn take(&mut self) -> Option<u8> {
        let byte = *self.rest().first()?;
        self.position += 1;
        Some(byte)
    }

    /// What comes after spaces and comments. It has one byte, or it is the first one of a character of a text.
    fn next(&mut self) -> Result<Option<u8>, Error> {
        loop {
            let rest = self.rest();
            match rest {
                [b' ' | b'\t' | b'\r' | b'\n', ..] => self.position += 1,
                [b'/', b'*', comment @ ..] => {
                    self.position += 4 + comment.windows(2).position(|it| it == b"*/").ok_or_else(malformed)?;
                }
                [b'/', b'/', ..] | [b'#', ..] => {
                    self.position += rest.iter().position(|it| matches!(it, b'\n' | b'\r')).map_or(rest.len(), |it| it + 1);
                }
                _ => return Ok(self.take()),
            }
        }
    }

    fn expect_next(&mut self) -> Result<u8, Error> {
        self.next()?.ok_or_else(malformed)
    }

    /// The value that begins with this byte, in so many arrays and objects
    fn value(&mut self, first: u8, depth: usize) -> Result<Json, Error> {
        if matches!(first, b'[' | b'{') && depth >= MAX_DEPTH {
            return Err(ErrorKind::Limit("the depth of JSON").into());
        }
        Ok(match first {
            b'[' => Json::Array(self.array(depth + 1)?),
            b'{' => Json::Object(self.object(depth + 1)?),
            b'"' | b'\'' => Json::Text(self.quoted(first)?),
            _ => {
                let word = self.word()?;
                if word.eq_ignore_ascii_case("null") {
                    Json::Null
                } else if word.eq_ignore_ascii_case("true") {
                    Json::Bool(true)
                } else if word.eq_ignore_ascii_case("false") {
                    Json::Bool(false)
                } else if word.len() <= MAX_NUMBER && is_number(word.as_bytes()) {
                    Json::Number(word.into())
                } else {
                    Json::Text(word.into())
                }
            }
        })
    }

    /// Nothing between two commas is a null
    fn array(&mut self, depth: usize) -> Result<Vec<Json>, Error> {
        let mut values = Vec::new();
        let mut first = self.expect_next()?;
        if first == b']' {
            return Ok(values);
        }
        loop {
            if matches!(first, b']' | b',' | b';') {
                self.position -= 1;
                values.push(Json::Null);
            } else {
                values.push(self.value(first, depth)?);
            }
            match self.expect_next()? {
                b']' => return Ok(values),
                b',' | b';' => first = self.expect_next()?,
                _ => return Err(malformed()),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Object, Error> {
        let mut entries = Vec::new();
        let mut first = self.expect_next()?;
        if first == b'}' {
            return Ok(Object::default());
        }
        loop {
            let name = match first {
                b'"' | b'\'' => self.quoted(first)?,
                _ => self.word()?.into(),
            };
            match self.expect_next()? {
                b':' => {}
                b'=' => {
                    self.skip(">");
                }
                _ => return Err(malformed()),
            }
            let value = self.expect_next()?;
            entries.push((name, self.value(value, depth)?));
            match self.expect_next()? {
                b'}' => return Ok(Object::new(entries)),
                b',' | b';' => first = self.expect_next()?,
                _ => return Err(malformed()),
            }
        }
    }

    /// Without quotes, and its first byte is already taken. It has at least one character.
    fn word(&mut self) -> Result<&'a str, Error> {
        self.position -= 1;
        let rest = self.rest();
        let length = rest.iter().position(|it| b"/\\;#={}[]:, \t\x0C\r\n".contains(it)).unwrap_or(rest.len());
        let word = self.text.get(self.position..self.position + length).filter(|it| !it.is_empty()).ok_or_else(malformed)?;
        self.position += length;
        Ok(word)
    }

    /// Up to the same quote
    fn quoted(&mut self, quote: u8) -> Result<Text, Error> {
        let mut units: Option<Vec<u16>> = None;
        loop {
            let length = self.rest().iter().position(|it| *it == quote || *it == b'\\').ok_or_else(malformed)?;
            let part = self.text.get(self.position..self.position + length).ok_or_else(malformed)?;
            self.position += length;
            if self.take() == Some(quote) {
                return Ok(match units {
                    None => part.into(),
                    Some(units) => Text::from_utf16(units.into_iter().chain(part.encode_utf16())),
                });
            }
            let units = units.get_or_insert_default();
            units.extend(part.encode_utf16());
            units.push(self.escaped()?);
        }
    }

    fn escaped(&mut self) -> Result<u16, Error> {
        Ok(match self.take().ok_or_else(malformed)? {
            b'u' => {
                let mut unit = 0;
                for _ in 0..4 {
                    let digit = self.take().and_then(|it| char::from(it).to_digit(16)).ok_or_else(malformed)?;
                    unit = unit << 4 | digit as u16;
                }
                unit
            }
            b't' => 0x9,
            b'b' => 0x8,
            b'n' => 0xA,
            b'r' => 0xD,
            b'f' => 0xC,
            same @ (b'\n' | b'\'' | b'"' | b'\\' | b'/') => u16::from(same),
            _ => return Err(malformed()),
        })
    }
}

fn is_number(text: &[u8]) -> bool {
    /// What comes after the digits, of which there has to be one
    fn after_digits(text: &[u8]) -> Option<&[u8]> {
        let length = text.iter().position(|it| !it.is_ascii_digit()).unwrap_or(text.len());
        text.get(length..).filter(|_| length > 0)
    }
    let text = text.strip_prefix(b"-").unwrap_or(text);
    let mut rest = match text {
        [b'0', rest @ ..] => Some(rest),
        _ => after_digits(text),
    };
    if let Some([b'.', fraction @ ..]) = rest {
        rest = after_digits(fraction);
    }
    if let Some([b'e' | b'E', exponent @ ..]) = rest {
        rest = after_digits(exponent.strip_prefix(b"-").or(exponent.strip_prefix(b"+")).unwrap_or(exponent));
    }
    rest.is_some_and(<[u8]>::is_empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_json() {
        let nested = |depth: usize| Json::parse(&("[".repeat(depth) + &"]".repeat(depth)));
        assert!(nested(MAX_DEPTH).is_ok());
        assert!(nested(MAX_DEPTH + 1).is_err());
        assert!(Json::parse(&"{a:".repeat(100_000)).is_err());
        let many = (0..60_000).map(|it| format!("{}:1", it % 50_000)).collect::<Vec<_>>().join(",");
        let Ok(Json::Object(object)) = Json::parse(&format!("{{{many}}}")) else { panic!() };
        assert_eq!(object.0.len(), 50_000);
    }
}
