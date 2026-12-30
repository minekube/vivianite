//! SNBT, which is NBT as a text. It is in the hover events of texts up to 1.20.4.
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/stringified/TagStringWriter.java
// Ported from MCStructs: snbt.SNbt, snbt.impl.v1_12.*, snbt.impl.v1_13.SNbtDeserializer_v1_13, snbt.impl.v1_14.*

use super::{Fault, Part, old_snbt};
use crate::java;
use crate::nbt::{Compound, List, Tag, TagKind, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    V1_7,
    V1_8,
    /// Also 1.13
    V1_12,
    /// Texts can also have single quotes
    V1_14,
    /// `toString` of a tag of ViaNBT, which nobody reads
    Via,
}

const MAX_DEPTH: usize = 512;

impl Dialect {
    pub(super) fn read(self, text: &Text) -> Part<Tag> {
        if matches!(self, Self::V1_7 | Self::V1_8) {
            return old_snbt::Reader::new(self == Self::V1_7).read(text);
        }
        let mut reader = Reader { rest: text.as_bytes(), has_single_quotes: self == Self::V1_14 };
        let compound = reader.compound(0)?;
        reader.skip_spaces();
        if reader.rest.is_empty() { Ok(Tag::Compound(compound)) } else { Err(Fault::Snbt) }
    }

    pub(super) fn write(self, tag: &Tag) -> Part<Text> {
        let mut output = Vec::new();
        match self {
            Self::V1_7 | Self::V1_8 => old_snbt::write(tag, self == Self::V1_7, &mut output)?,
            Self::V1_12 | Self::V1_14 | Self::Via => self.write_tag(tag, &mut output)?,
        }
        Ok(Text::from_bytes(output))
    }

    fn write_tag(self, tag: &Tag, output: &mut Vec<u8>) -> Part<()> {
        match tag {
            Tag::String(it) => self.write_quoted(it, output),
            Tag::ByteArray(it) => {
                write_array(it.iter().map(|it| i64::from(*it as i8)), "B;", if self == Self::Via { "b" } else { "B" }, output)
            }
            Tag::IntArray(it) => write_array(it.iter().map(|it| i64::from(*it)), "I;", "", output),
            Tag::LongArray(it) => write_array(it.iter().copied(), "L;", if self == Self::Via { "l" } else { "L" }, output),
            Tag::List(it) => {
                output.push(b'[');
                for (index, tag) in it.tags().iter().enumerate() {
                    if index > 0 {
                        output.push(b',');
                    }
                    self.write_tag(tag, output)?;
                }
                output.push(b']');
            }
            Tag::Compound(it) => {
                output.push(b'{');
                for (index, (name, tag)) in it.iter().enumerate() {
                    if index > 0 {
                        output.push(b',');
                    }
                    if (self == Self::Via || !name.is_empty()) && name.as_bytes().iter().all(|it| is_plain(*it)) {
                        output.extend_from_slice(name.as_bytes());
                    } else {
                        self.write_quoted(name, output);
                    }
                    output.push(b':');
                    self.write_tag(tag, output)?;
                }
                output.push(b'}');
            }
            number => write_number(number, output)?,
        }
        Ok(())
    }

    /// Since 1.14 the first quote in it decides, so that it needs no escape
    fn write_quoted(self, text: &Text, output: &mut Vec<u8>) {
        let first = text.as_bytes().iter().find(|it| matches!(it, b'"' | b'\''));
        let quote = if self == Self::V1_14 && first == Some(&b'"') { b'\'' } else { b'"' };
        output.push(quote);
        for byte in text.as_bytes() {
            if *byte == b'\\' || *byte == quote {
                output.push(b'\\');
            }
            output.push(*byte);
        }
        output.push(quote);
    }
}

pub(super) fn write_number(number: &Tag, output: &mut Vec<u8>) -> Part<()> {
    output.extend_from_slice(java::value_text(number).map_err(|_| Fault::Snbt)?.as_bytes());
    output.extend_from_slice(match number.kind() {
        TagKind::Byte => b"b",
        TagKind::Short => b"s",
        TagKind::Long => b"L",
        TagKind::Float => b"f",
        TagKind::Double => b"d",
        _ => b"",
    });
    Ok(())
}

fn write_array(numbers: impl Iterator<Item = i64>, start: &str, end: &str, output: &mut Vec<u8>) {
    output.push(b'[');
    output.extend_from_slice(start.as_bytes());
    for (index, number) in numbers.enumerate() {
        if index > 0 {
            output.push(b',');
        }
        output.extend_from_slice(number.to_string().as_bytes());
        output.extend_from_slice(end.as_bytes());
    }
    output.push(b']');
}

/// What needs no quotes
fn is_plain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"._+-".contains(&byte)
}

/// How many bytes the first character has if it is a `Character.isWhitespace`
pub(super) fn space_length(text: &[u8]) -> usize {
    match text {
        [b'\t'..=b'\r' | 0x1C..=b' ', ..] => 1,
        // U+1680, U+2000 to U+200A without U+2007, U+2028, U+2029, U+205F and U+3000
        [0xE1, 0x9A, 0x80, ..] | [0xE2, 0x80, 0x80..=0x86 | 0x88..=0x8A | 0xA8 | 0xA9, ..] => 3,
        [0xE2, 0x81, 0x9F, ..] | [0xE3, 0x80, 0x80, ..] => 3,
        _ => 0,
    }
}

struct Reader<'a> {
    rest: &'a [u8],
    has_single_quotes: bool,
}

impl<'a> Reader<'a> {
    fn skip(&mut self, count: usize) {
        self.rest = self.rest.get(count..).unwrap_or_default();
    }

    fn skip_spaces(&mut self) {
        while let length @ 1.. = space_length(self.rest) {
            self.skip(length);
        }
    }

    fn expect(&mut self, wanted: u8) -> Part<()> {
        self.skip_spaces();
        if self.rest.first() != Some(&wanted) {
            return Err(Fault::Snbt);
        }
        self.skip(1);
        Ok(())
    }

    fn is_quote(&self, byte: u8) -> bool {
        byte == b'"' || self.has_single_quotes && byte == b'\''
    }

    /// Whether there is a comma, after which there has to be something
    fn has_next(&mut self) -> Part<bool> {
        self.skip_spaces();
        if self.rest.first() != Some(&b',') {
            return Ok(false);
        }
        self.skip(1);
        self.skip_spaces();
        if self.rest.is_empty() { Err(Fault::Snbt) } else { Ok(true) }
    }

    fn compound(&mut self, depth: usize) -> Part<Compound> {
        self.expect(b'{')?;
        self.skip_spaces();
        let mut entries = Vec::new();
        while !matches!(self.rest, [] | [b'}', ..]) {
            let name = match self.rest {
                [quote, ..] if self.is_quote(*quote) => self.quoted(*quote)?,
                _ => self.word().into(),
            };
            if name.is_empty() {
                return Err(Fault::Snbt);
            }
            self.expect(b':')?;
            entries.push((name, self.value(depth)?));
            if !self.has_next()? {
                break;
            }
        }
        self.expect(b'}')?;
        Ok(entries.into_iter().collect())
    }

    /// In so many compounds and lists
    fn value(&mut self, depth: usize) -> Part<Tag> {
        self.skip_spaces();
        match self.rest {
            [] => Err(Fault::Snbt),
            [b'{' | b'[', ..] if depth >= MAX_DEPTH => Err(Fault::Snbt),
            [b'{', ..] => Ok(Tag::Compound(self.compound(depth + 1)?)),
            [b'[', kind, b';', ..] if !self.is_quote(*kind) => self.array(*kind, depth + 1),
            [b'[', ..] => Ok(Tag::List(self.list(depth + 1)?)),
            [quote, ..] if self.is_quote(*quote) => Ok(Tag::String(self.quoted(*quote)?)),
            _ => match self.word() {
                "" => Err(Fault::Snbt),
                word => Ok(primitive(word)),
            },
        }
    }

    fn list(&mut self, depth: usize) -> Part<List> {
        self.skip(1);
        self.skip_spaces();
        if self.rest.is_empty() {
            return Err(Fault::Snbt);
        }
        let mut list = List::default();
        while self.rest.first() != Some(&b']') {
            list.push(self.value(depth)?).map_err(|_| Fault::Thrown)?;
            if !self.has_next()? {
                break;
            }
        }
        self.expect(b']')?;
        Ok(list)
    }

    fn array(&mut self, kind: u8, depth: usize) -> Part<Tag> {
        self.skip(3);
        self.skip_spaces();
        if self.rest.is_empty() || !matches!(kind, b'B' | b'I' | b'L') {
            return Err(Fault::Snbt);
        }
        let mut tags = Vec::new();
        while self.rest.first() != Some(&b']') {
            tags.push(self.value(depth)?);
            if !self.has_next()? {
                break;
            }
        }
        self.expect(b']')?;
        let array = match kind {
            b'B' => {
                tags.iter().map(|it| if let Tag::Byte(it) = it { Some(*it as u8) } else { None }).collect::<Option<_>>().map(Tag::ByteArray)
            }
            b'I' => tags.iter().map(|it| if let Tag::Int(it) = it { Some(*it) } else { None }).collect::<Option<_>>().map(Tag::IntArray),
            _ => tags.iter().map(|it| if let Tag::Long(it) = it { Some(*it) } else { None }).collect::<Option<_>>().map(Tag::LongArray),
        };
        array.ok_or(Fault::Snbt)
    }

    /// Without quotes, it can be empty
    fn word(&mut self) -> &'a str {
        let length = self.rest.iter().position(|it| !is_plain(*it)).unwrap_or(self.rest.len());
        let word = self.rest.get(..length).and_then(|it| std::str::from_utf8(it).ok()).unwrap_or_default();
        self.skip(length);
        word
    }

    fn quoted(&mut self, quote: u8) -> Part<Text> {
        self.skip(1);
        let mut text = Vec::new();
        loop {
            let length = self.rest.iter().position(|it| *it == quote || *it == b'\\').ok_or(Fault::Snbt)?;
            text.extend_from_slice(self.rest.get(..length).unwrap_or_default());
            self.skip(length);
            match self.rest {
                [b'\\', escaped, ..] if *escaped == quote || *escaped == b'\\' => {
                    text.push(*escaped);
                    self.skip(2);
                }
                [b'\\', ..] => return Err(Fault::Snbt),
                _ => {
                    self.skip(1);
                    return Ok(Text::from_bytes(text));
                }
            }
        }
    }
}

/// What a word without quotes means
fn primitive(word: &str) -> Tag {
    let without_last = || word.get(..word.len().saturating_sub(1)).unwrap_or_default();
    let tag = match word.as_bytes().last().map(u8::to_ascii_lowercase) {
        _ if word.eq_ignore_ascii_case("false") => Some(Tag::Byte(0)),
        _ if word.eq_ignore_ascii_case("true") => Some(Tag::Byte(1)),
        Some(b'f') if is_decimal(without_last(), false) => without_last().parse().ok().map(Tag::Float),
        Some(b'd') if is_decimal(without_last(), false) => without_last().parse().ok().map(Tag::Double),
        Some(b'b') if is_whole(without_last()) => without_last().parse().ok().map(Tag::Byte),
        Some(b's') if is_whole(without_last()) => without_last().parse().ok().map(Tag::Short),
        Some(b'l') if is_whole(without_last()) => without_last().parse().ok().map(Tag::Long),
        _ if is_whole(word) => word.parse().ok().map(Tag::Int),
        _ if is_decimal(word, true) => word.parse().ok().map(Tag::Double),
        _ => None,
    };
    tag.unwrap_or_else(|| Tag::String(word.into()))
}

fn without_sign(text: &str) -> &str {
    text.strip_prefix(['-', '+']).unwrap_or(text)
}

/// `[-+]?(?:0|[1-9][0-9]*)`
fn is_whole(text: &str) -> bool {
    let digits = without_sign(text);
    !digits.is_empty() && digits.bytes().all(|it| it.is_ascii_digit()) && (digits == "0" || !digits.starts_with('0'))
}

/// `[-+]?(?:[0-9]+[.]?|[0-9]*[.][0-9]+)(?:e[-+]?[0-9]+)?`, or only with a point
fn is_decimal(text: &str, needs_point: bool) -> bool {
    let are_digits = |it: &str| it.bytes().all(|it| it.is_ascii_digit());
    let (number, exponent) = without_sign(text).split_once(['e', 'E']).unwrap_or((without_sign(text), "0"));
    let exponent = without_sign(exponent);
    let is_number = match number.split_once('.') {
        None => !needs_point && !number.is_empty() && are_digits(number),
        Some((whole, fraction)) => number.len() > 1 && are_digits(whole) && are_digits(fraction),
    };
    is_number && !exponent.is_empty() && are_digits(exponent)
}
