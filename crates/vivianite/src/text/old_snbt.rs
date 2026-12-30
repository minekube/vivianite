//! SNBT of 1.7 to 1.11, which takes nearly everything apart at commas and colons, and has no way back for much of what it writes
// Ported from MCStructs: snbt.impl.v1_7.*, snbt.impl.v1_8.*

use super::snbt::space_length;
use super::{Fault, Part};
use crate::java;
use crate::nbt::{List, Tag, Text};

const MAX_DEPTH: usize = 512;
/// How many bytes are looked at. Java can look through all that is left for each part.
const MAX_WORK: usize = 1 << 25;

/// `String.trim`
fn trim(mut text: &[u8]) -> &[u8] {
    while let [0..=b' ', rest @ ..] = text {
        text = rest;
    }
    while let [rest @ .., 0..=b' '] = text {
        text = rest;
    }
    text
}

fn without_ends(text: &[u8]) -> Part<&[u8]> {
    text.get(1..text.len().saturating_sub(1)).ok_or(Fault::Thrown)
}

/// `replace("\\\"", "\"")`
fn unescaped(text: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(text.len());
    let mut rest = text;
    while let [first, after @ ..] = rest {
        rest = match after {
            [b'"', after @ ..] if *first == b'\\' => {
                output.push(b'"');
                after
            }
            _ => {
                output.push(*first);
                after
            }
        };
    }
    output
}

pub(super) struct Reader {
    /// 1.7 itself
    is_older: bool,
    left: usize,
}

impl Reader {
    pub(super) fn new(is_older: bool) -> Self {
        Self { is_older, left: MAX_WORK }
    }

    pub(super) fn read(mut self, text: &Text) -> Part<Tag> {
        let text = trim(text.as_bytes());
        let is_compound = text.starts_with(b"{");
        if !is_compound && !self.is_older || self.count(text)? != 1 {
            return Err(Fault::Snbt);
        }
        let value = if is_compound { text } else { self.split(text)?.1 };
        self.tag(value, 0)
    }

    fn work(&mut self, bytes: usize) -> Part<()> {
        self.left = self.left.checked_sub(bytes).ok_or(Fault::Limit)?;
        Ok(())
    }

    /// 1.7 doesn't look whether the `\` has one itself
    fn is_escaped(&self, text: &[u8], at: usize) -> bool {
        let before = text.get(..at).unwrap_or_default().iter().rev().take_while(|it| **it == b'\\').count();
        if self.is_older { before > 0 } else { before % 2 == 1 }
    }

    /// `getTagCount`, which mostly checks the brackets
    fn count(&mut self, text: &[u8]) -> Part<usize> {
        self.work(text.len())?;
        let (mut brackets, mut is_quoted, mut count) = (Vec::new(), false, 0);
        for (at, byte) in text.iter().enumerate() {
            match byte {
                b'"' if self.is_escaped(text, at) => {
                    if !is_quoted {
                        return Err(Fault::Snbt);
                    }
                }
                b'"' => is_quoted = !is_quoted,
                _ if is_quoted => {}
                b'{' | b'[' => {
                    count += usize::from(brackets.is_empty());
                    brackets.push(*byte);
                }
                _ => close(*byte, &mut brackets)?,
            }
        }
        if is_quoted || !brackets.is_empty() {
            return Err(Fault::Snbt);
        }
        Ok(if count == 0 && !text.is_empty() { 1 } else { count })
    }

    /// `getCharIndex`: outside of quotes, and in front of the first bracket
    fn find(&mut self, text: &[u8], wanted: u8) -> Part<Option<usize>> {
        let (mut is_quoted, mut found, mut length) = (false, None, text.len());
        for (at, byte) in text.iter().enumerate() {
            match byte {
                b'"' if !self.is_escaped(text, at) => is_quoted = !is_quoted,
                b'"' => {}
                _ if is_quoted => {}
                it if *it == wanted || matches!(it, b'{' | b'[') => {
                    found = (*it == wanted).then_some(at);
                    length = at;
                    break;
                }
                _ => {}
            }
        }
        self.work(length)?;
        Ok(found)
    }

    /// `findPair`: the first one in front of a comma
    fn pair<'a>(&mut self, text: &'a [u8], is_array: bool) -> Part<&'a [u8]> {
        let mut colon = self.find(text, b':')?;
        let comma = self.find(text, b',')?;
        if is_array {
            colon = colon.filter(|colon| comma.is_some_and(|comma| *colon <= comma));
        } else if colon.is_none() || comma.is_some_and(|comma| Some(comma) < colon) {
            return Err(Fault::Snbt);
        }
        let mut brackets = Vec::new();
        let (mut quote_end, mut is_quoted, mut has_content, mut is_string) = (0, false, false, false);
        let mut at = colon.map_or(0, |it| it + 1);
        while let Some(byte) = text.get(at) {
            self.work(1)?;
            match byte {
                b'"' if self.is_escaped(text, at) => {
                    if !is_quoted {
                        return Err(Fault::Snbt);
                    }
                }
                b'"' => {
                    is_quoted = !is_quoted;
                    is_string |= is_quoted && !has_content;
                    if !is_quoted {
                        quote_end = at;
                    }
                }
                _ if is_quoted => {}
                b'{' | b'[' => brackets.push(*byte),
                b',' if brackets.is_empty() => return Ok(text.get(..at).unwrap_or_default()),
                _ => close(*byte, &mut brackets)?,
            }
            let spaces = space_length(text.get(at..).unwrap_or_default());
            if spaces == 0 {
                if !is_quoted && is_string && quote_end != at {
                    return Ok(text.get(..=quote_end).unwrap_or_default());
                }
                has_content = true;
            }
            at += spaces.max(1);
        }
        Ok(text)
    }

    /// `find`: the name and the value
    fn split<'a>(&mut self, text: &'a [u8]) -> Part<(&'a [u8], &'a [u8])> {
        let colon = if self.is_older { text.iter().position(|it| *it == b':') } else { self.find(text, b':')? };
        let (name, value) = colon.and_then(|it| text.split_at_checked(it)).ok_or(Fault::Snbt)?;
        Ok((trim(name), trim(value.get(1..).unwrap_or_default())))
    }

    fn tag(&mut self, text: &[u8], depth: usize) -> Part<Tag> {
        if depth >= MAX_DEPTH {
            return Err(Fault::Limit);
        }
        let text = trim(text);
        if self.is_older {
            self.count(text)?;
        }
        let end = match text.first() {
            Some(b'{') => b'}',
            Some(b'[') if !self.is_array(text) => b']',
            _ => return self.primitive(text),
        };
        if self.is_older && text.last() != Some(&end) {
            return Err(Fault::Snbt);
        }
        let mut rest = without_ends(text)?;
        let (mut entries, mut list) = (Vec::new(), List::default());
        while !rest.is_empty() {
            let pair = self.pair(rest, end == b']')?;
            if pair.is_empty() && self.is_older {
                // Java never comes to an end here
                return Err(Fault::Limit);
            }
            if !pair.is_empty() && end == b'}' {
                let (name, value) = self.split(pair)?;
                entries.push((Text::from_bytes(name.into()), self.tag(value, depth + 1)?));
            } else if !pair.is_empty() {
                let pair = trim(pair);
                let is_whole = matches!(pair.first(), Some(b'{' | b'['));
                let value = if is_whole { pair } else { self.split(pair).map_or(pair, |it| it.1) };
                // What is of another kind is left out
                let _ = list.push(self.tag(value, depth + 1)?);
            }
            match rest.get(pair.len()..) {
                Some([b',' | b'{' | b'}' | b'[' | b']', after @ ..]) => rest = after,
                Some([_, ..]) => return Err(Fault::Snbt),
                _ => break,
            }
        }
        Ok(if end == b'}' { Tag::Compound(entries.into_iter().collect()) } else { Tag::List(list) })
    }

    /// `\[[-+\d|,\s]+]`, in 1.7 without the plus
    fn is_array(&self, text: &[u8]) -> bool {
        let is_part = |it: &u8| matches!(it, b'-' | b'0'..=b'9' | b'|' | b',' | b' ' | b'\t'..=b'\r') || *it == b'+' && !self.is_older;
        text.len() > 2 && text.last() == Some(&b']') && without_ends(text).is_ok_and(|it| it.iter().all(is_part))
    }

    fn primitive(&self, text: &[u8]) -> Part<Tag> {
        if let Some(word) = std::str::from_utf8(text).ok().filter(|it| !it.is_empty()) {
            let (number, last) = word.split_at_checked(word.len() - 1).unwrap_or_default();
            // The `|` is in the pattern of Java, and doubles come first
            let tag = match last {
                "d" | "D" | "|" if is_decimal(number) => number.parse().ok().map(Tag::Double),
                "f" | "F" if is_decimal(number) => number.parse().ok().map(Tag::Float),
                "b" | "B" if is_whole(number) => number.parse().ok().map(Tag::Byte),
                "l" | "L" if is_whole(number) => number.parse().ok().map(Tag::Long),
                "s" | "S" if is_whole(number) => number.parse().ok().map(Tag::Short),
                _ if is_whole(word) => word.parse().ok().map(Tag::Int),
                _ if is_decimal(word) => word.parse().ok().map(Tag::Double),
                _ if word.eq_ignore_ascii_case("false") => Some(Tag::Byte(0)),
                _ if word.eq_ignore_ascii_case("true") => Some(Tag::Byte(1)),
                _ => None,
            };
            if let Some(tag) = tag {
                return Ok(tag);
            }
        }
        if let [b'[', content @ .., b']'] = text {
            return Ok(self.array(content).unwrap_or_else(|| Tag::String(Text::from_bytes(text.into()))));
        }
        let is_quoted = matches!(text, [b'"', .., b'"'] | [b'"']) && !(self.is_older && text.len() <= 2);
        let content = unescaped(if is_quoted { without_ends(text)? } else { text });
        if self.is_older {
            return Ok(Tag::String(Text::from_bytes(content)));
        }
        let mut output = Vec::with_capacity(content.len());
        let mut rest = content.as_slice();
        while let [first, after @ ..] = rest {
            output.push(*first);
            rest = if *first == b'\\' && after.first() == Some(&b'\\') { after.get(1..).unwrap_or_default() } else { after };
        }
        Ok(Tag::String(Text::from_bytes(output)))
    }

    fn array(&self, content: &[u8]) -> Option<Tag> {
        let number = |it: &[u8]| java::parse_int(Some(std::str::from_utf8(trim(it)).ok()?)).ok();
        let mut parts = content.split(|it| *it == b',').collect::<Vec<_>>();
        while parts.last().is_some_and(|it| it.is_empty()) {
            parts.pop();
        }
        if !self.is_older {
            parts.retain(|it| !it.is_empty());
        } else if parts.len() <= 1 {
            parts = vec![content];
        }
        Some(Tag::IntArray(parts.into_iter().map(number).collect::<Option<_>>()?))
    }
}

/// `checkBrackets`
fn close(byte: u8, brackets: &mut Vec<u8>) -> Part<()> {
    let open = match byte {
        b'}' => b'{',
        b']' => b'[',
        _ => return Ok(()),
    };
    if brackets.pop() == Some(open) { Ok(()) } else { Err(Fault::Snbt) }
}

/// `[-+]?[0-9]+`
fn is_whole(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|it| it.is_ascii_digit())
}

/// `[-+]?[0-9]*\.?[0-9]+`
fn is_decimal(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or(("", digits));
    !fraction.is_empty() && whole.bytes().chain(fraction.bytes()).all(|it| it.is_ascii_digit())
}

pub(super) fn write(tag: &Tag, is_older: bool, output: &mut Vec<u8>) -> Part<()> {
    let separate = |output: &mut Vec<u8>, index: usize| {
        if index > 0 && !is_older {
            output.push(b',');
        }
    };
    // 1.7 has a comma after each one
    let end = |output: &mut Vec<u8>| {
        if is_older {
            output.push(b',');
        }
    };
    match tag {
        Tag::String(it) => {
            output.push(b'"');
            for byte in it.as_bytes() {
                if *byte == b'"' && !is_older {
                    output.push(b'\\');
                }
                output.push(*byte);
            }
            output.push(b'"');
        }
        Tag::List(it) => {
            output.push(b'[');
            for (index, tag) in it.tags().iter().enumerate() {
                separate(output, index);
                output.extend_from_slice(format!("{index}:").as_bytes());
                write(tag, is_older, output)?;
                end(output);
            }
            output.push(b']');
        }
        Tag::Compound(it) => {
            output.push(b'{');
            for (index, (name, tag)) in it.iter().enumerate() {
                separate(output, index);
                output.extend_from_slice(name.as_bytes());
                output.push(b':');
                write(tag, is_older, output)?;
                end(output);
            }
            output.push(b'}');
        }
        Tag::IntArray(it) => {
            output.push(b'[');
            it.iter().for_each(|it| output.extend_from_slice(format!("{it},").as_bytes()));
            output.push(b']');
        }
        Tag::ByteArray(it) if !is_older => output.extend_from_slice(format!("[{} bytes]", it.len()).as_bytes()),
        Tag::ByteArray(_) | Tag::LongArray(_) => return Err(Fault::Snbt),
        number => super::snbt::write_number(number, output)?,
    }
    Ok(())
}
