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
    /// The names have to be different ones
    pub(crate) fn of(entries: Vec<(Text, Json)>) -> Self {
        Self(entries)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Text, &Json)> {
        self.0.iter().map(|(name, value)| (name, value))
    }

    /// How many entries it has
    #[allow(clippy::len_without_is_empty)]
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, name: &str) -> Option<&Json> {
        self.0.iter().find(|it| it.0 == *name).map(|it| &it.1)
    }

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

    pub(crate) fn take(&mut self, name: &str) -> Option<Json> {
        let place = self.0.iter().position(|it| it.0 == *name)?;
        Some(self.0.remove(place).1)
    }

    pub fn remove(&mut self, name: &str) {
        self.0.retain(|it| it.0.as_bytes() != name.as_bytes());
    }
}

impl Json {
    /// `JsonParser.parseString`, which doesn't look at what comes after a null
    pub fn parse(text: &str) -> Result<Self, Error> {
        Self::parse_bytes(text.as_bytes())
    }

    /// As [Json::parse], and halves of surrogate pairs stay
    pub fn parse_text(text: &Text) -> Result<Self, Error> {
        Self::parse_bytes(text.as_bytes())
    }

    fn parse_bytes(text: &[u8]) -> Result<Self, Error> {
        match Self::parse_first(text)? {
            None | Some((Self::Null, _)) => Ok(Self::Null),
            Some((json, true)) => Ok(json),
            Some((_, false)) => Err(malformed()),
        }
    }

    /// `Gson.fromJson`, `None` if there is nothing
    pub fn parse_all(text: &str) -> Result<Option<Self>, Error> {
        match Self::parse_first(text.as_bytes())? {
            None => Ok(None),
            Some((json, true)) => Ok(Some(json)),
            Some((_, false)) => Err(malformed()),
        }
    }

    /// With a `JsonReader` that isn't lenient. It doesn't look at what comes after the value, and nothing is a null.
    pub(crate) fn parse_strictly(text: &Text) -> Result<Self, Error> {
        let mut parser = Parser { text: text.as_bytes(), position: 0, is_strict: true };
        parser.skip("\u{FEFF}");
        let Some(first) = parser.next()? else { return Ok(Self::Null) };
        parser.value(first, 0)
    }

    /// And whether it is all. In front of it there can be comments, after it only spaces.
    pub(crate) fn parse_first(text: &[u8]) -> Result<Option<(Self, bool)>, Error> {
        let mut parser = Parser { text, position: 0, is_strict: false };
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
        output.push_str(&self.to_text().to_utf8());
    }

    /// As [Json::write], and halves of surrogate pairs stay
    pub fn to_text(&self) -> Text {
        self.text_as(Style { is_for_html: false, has_nulls: true })
    }

    /// `Gson.toJson` with `disableHtmlEscaping`, which leaves out nulls in objects
    pub(crate) fn to_text_without_nulls(&self) -> Text {
        self.text_as(Style { is_for_html: false, has_nulls: false })
    }

    /// `Gson.toJson`
    pub(crate) fn to_html(&self) -> Text {
        self.text_as(Style { is_for_html: true, has_nulls: false })
    }

    fn text_as(&self, style: Style) -> Text {
        let mut output = Vec::new();
        self.write_as(&mut output, style);
        Text::from_bytes(output)
    }

    /// `Gson.toJson`, which writes some signs so that they mean nothing in HTML, and leaves out nulls in objects
    pub fn write_for_html(&self, output: &mut String) {
        output.push_str(&self.to_html().to_utf8());
    }

    fn write_as(&self, output: &mut Vec<u8>, style: Style) {
        match self {
            Self::Null => output.extend_from_slice(b"null"),
            Self::Bool(_) | Self::Number(_) => output.extend_from_slice(self.as_text().unwrap_or_default().as_bytes()),
            Self::Text(it) => write_text(output, it, style.is_for_html),
            Self::Array(all) => {
                output.push(b'[');
                for (index, value) in all.iter().enumerate() {
                    if index > 0 {
                        output.push(b',');
                    }
                    value.write_as(output, style);
                }
                output.push(b']');
            }
            Self::Object(all) => {
                output.push(b'{');
                let shown = all.0.iter().filter(|it| style.has_nulls || !matches!(it.1, Self::Null));
                for (index, (name, value)) in shown.enumerate() {
                    if index > 0 {
                        output.push(b',');
                    }
                    write_text(output, name, style.is_for_html);
                    output.push(b':');
                    value.write_as(output, style);
                }
                output.push(b'}');
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Style {
    is_for_html: bool,
    has_nulls: bool,
}

/// The digits of a number, and how many zeros come after them, or if it is negative how many digits are behind the point.
/// Gson takes no exponent of 10,000 or more.
pub(crate) fn scaled(number: &str) -> Option<(impl Iterator<Item = u8> + Clone, i64)> {
    const MAX_SCALE: i64 = 10_000;
    let (digits, exponent) = number.split_once(['e', 'E']).unwrap_or((number, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let shift = exponent.parse::<i64>().ok()?.checked_sub(fraction.len() as i64)?;
    (shift.abs() < MAX_SCALE).then(|| (whole.bytes().chain(fraction.bytes()).filter(u8::is_ascii_digit), shift))
}

/// `BigDecimal.longValue` of a number: the last 64 bits of what stands before the point
fn low_bits(number: &str) -> Option<i64> {
    let (digits, shift) = scaled(number)?;
    let count = digits.clone().count().saturating_sub(shift.min(0).unsigned_abs() as usize);
    let zeros = std::iter::repeat_n(b'0', shift.max(0) as usize);
    let value = digits.take(count).chain(zeros).fold(0_i64, |value, digit| value.wrapping_mul(10).wrapping_add(i64::from(digit - b'0')));
    Some(if number.starts_with('-') { value.wrapping_neg() } else { value })
}

fn write_text(output: &mut Vec<u8>, text: &Text, is_for_html: bool) {
    output.push(b'"');
    let mut rest = text.as_bytes();
    while let [byte, after @ ..] = rest {
        rest = after;
        match byte {
            b'"' => output.extend_from_slice(b"\\\""),
            b'\\' => output.extend_from_slice(b"\\\\"),
            b'\t' => output.extend_from_slice(b"\\t"),
            0x8 => output.extend_from_slice(b"\\b"),
            b'\n' => output.extend_from_slice(b"\\n"),
            b'\r' => output.extend_from_slice(b"\\r"),
            0xC => output.extend_from_slice(b"\\f"),
            b'<' | b'>' | b'&' | b'=' | b'\'' if is_for_html => output.extend_from_slice(format!("\\u{byte:04x}").as_bytes()),
            0..=0x1F => output.extend_from_slice(format!("\\u{byte:04x}").as_bytes()),
            // U+2028 and U+2029 are ends of lines in JavaScript
            0xE2 if let [0x80, last @ (0xA8 | 0xA9), after @ ..] = after => {
                output.extend_from_slice(if *last == 0xA8 { b"\\u2028" } else { b"\\u2029" });
                rest = after;
            }
            _ => output.push(*byte),
        }
    }
    output.push(b'"');
}

fn malformed() -> Error {
    ErrorKind::Malformed("JSON").into()
}

struct Parser<'a> {
    text: &'a [u8],
    position: usize,
    /// Whether only JSON is taken, but for the case of `null`, `true` and `false` and for what is allowed in quotes
    is_strict: bool,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a [u8] {
        self.text.get(self.position..).unwrap_or_default()
    }

    fn skip(&mut self, what: &str) -> bool {
        let is_there = self.rest().starts_with(what.as_bytes());
        if is_there {
            self.position += what.len();
        }
        is_there
    }

    /// `checkLenient`
    fn check_lenient(&self) -> Result<(), Error> {
        if self.is_strict { Err(malformed()) } else { Ok(()) }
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
                [b'/' | b'#', ..] if self.is_strict => return Err(malformed()),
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
            // As in Gson, for which it is JSON like any other that is wrong
            return Err(ErrorKind::Malformed("the depth of JSON").into());
        }
        if first == b'\'' {
            self.check_lenient()?;
        }
        Ok(match first {
            b'[' => Json::Array(self.array(depth + 1)?),
            b'{' => Json::Object(self.object(depth + 1)?),
            b'"' | b'\'' => Json::Text(self.quoted(first)?),
            _ => {
                let word = self.word()?;
                if word.eq_ignore_ascii_case(b"null") {
                    Json::Null
                } else if word.eq_ignore_ascii_case(b"true") {
                    Json::Bool(true)
                } else if word.eq_ignore_ascii_case(b"false") {
                    Json::Bool(false)
                } else if let Some(number) = std::str::from_utf8(word).ok().filter(|it| it.len() <= MAX_NUMBER && is_number(it.as_bytes()))
                {
                    Json::Number(number.into())
                } else {
                    self.check_lenient()?;
                    Json::Text(Text::from_bytes(word.into()))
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
                self.check_lenient()?;
                self.position -= 1;
                values.push(Json::Null);
            } else {
                values.push(self.value(first, depth)?);
            }
            match self.expect_next()? {
                b']' => return Ok(values),
                b';' if self.is_strict => return Err(malformed()),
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
            if first != b'"' {
                self.check_lenient()?;
            }
            let name = match first {
                b'"' | b'\'' => self.quoted(first)?,
                _ => Text::from_bytes(self.word()?.into()),
            };
            match self.expect_next()? {
                b':' => {}
                b'=' if !self.is_strict => {
                    self.skip(">");
                }
                _ => return Err(malformed()),
            }
            let value = self.expect_next()?;
            entries.push((name, self.value(value, depth)?));
            match self.expect_next()? {
                b'}' => return Ok(Object::new(entries)),
                b';' if self.is_strict => return Err(malformed()),
                b',' | b';' => first = self.expect_next()?,
                _ => return Err(malformed()),
            }
        }
    }

    /// Without quotes, and its first byte is already taken. It has at least one character.
    fn word(&mut self) -> Result<&'a [u8], Error> {
        self.position -= 1;
        let rest = self.rest();
        let length = rest.iter().position(|it| b"/\\;#={}[]:, \t\x0C\r\n".contains(it)).unwrap_or(rest.len());
        let word = self.text.get(self.position..self.position + length).filter(|it| !it.is_empty()).ok_or_else(malformed)?;
        self.position += length;
        if matches!(self.rest(), [b'/' | b'\\' | b';' | b'#' | b'=', ..]) {
            self.check_lenient()?;
        }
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
                    None => Text::from_bytes(part.into()),
                    Some(units) => Text::from_utf16(units.into_iter().chain(Text::from_bytes(part.into()).units())),
                });
            }
            let units = units.get_or_insert_default();
            units.extend(Text::from_bytes(part.into()).units());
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
