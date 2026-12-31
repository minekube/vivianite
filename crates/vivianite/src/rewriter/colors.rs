//! Colors that stand in a text as `§` and a character, until 1.12.2 in all of them
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/ChatColorUtil.java

pub(crate) const COLOR: char = '§';
const SIGN: u16 = COLOR as u16;

/// Those that Java numbers, in the order of their numbers
const CODES: &str = "0123456789abcdefklmnor";

/// `getColorOrdinal`, -1 if it is none
pub(crate) fn ordinal(code: u16) -> i32 {
    CODES.encode_utf16().position(|it| it == code).map_or(-1, |it| it as i32)
}

pub(crate) fn is_code(code: u16) -> bool {
    ordinal(code) != -1
}

/// `stripColor`
pub(crate) fn strip(text: &str) -> String {
    let mut stripped = String::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(it) = rest.next() {
        let code = rest.clone().next().map(|it| it.to_ascii_lowercase());
        if it == COLOR && matches!(code, Some('0'..='9' | 'a'..='f' | 'k'..='o' | 'r' | 'x')) {
            rest.next();
        } else {
            stripped.push(it);
        }
    }
    stripped
}

// What follows is of ViaBackwards and works with the characters of Java, as a text may be cut between the two that are one.
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/utils/ChatUtil.java

/// `fromLegacy` and `fromLegacyPrefix`: without colors that nothing has, and not longer than old clients take it
pub(crate) fn from_legacy(text: &str, default: u16, limit: usize, is_prefix: bool) -> String {
    let mut text = without_unused(&text.encode_utf16().collect::<Vec<_>>(), default, is_prefix);
    text.truncate(limit);
    if text.last() == Some(&SIGN) {
        text.pop();
    }
    // Half of a character is a question mark for clients
    char::decode_utf16(text).map(|it| it.unwrap_or('?')).collect()
}

fn is_color(code: u16) -> bool {
    // `[0-f]`, which has more than the colors
    (u16::from(b'0')..=u16::from(b'f')).contains(&code)
}

fn is_color_or_format(code: u16) -> bool {
    is_color(code) || matches!(u8::try_from(code), Ok(b'k'..=b'o' | b'r'))
}

/// `\Z`
fn is_at_end(rest: &[u16]) -> bool {
    matches!(rest, [] | [0x0A | 0x0D | 0x85 | 0x2028 | 0x2029] | [0x0D, 0x0A])
}

/// How many codes follow each other
fn codes(text: &[u16], is: impl Fn(u16) -> bool) -> usize {
    text.as_chunks().0.iter().take_while(|&&[sign, code]| sign == SIGN && is(code)).count()
}

/// The first expression of Java and what it puts there instead: what stands in front of a reset, or of the end, has no effect, and
/// of colors only the last one has
fn without_useless(text: &[u16], is_prefix: bool) -> Vec<u16> {
    const RESET: [u16; 2] = [SIGN, b'r' as u16];
    let mut kept = Vec::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let after = |count: usize| rest.get(count * 2..).unwrap_or_default();
        let end = (0..=codes(rest, is_color_or_format)).rev().find_map(|count| {
            let after = after(count);
            if after.starts_with(&RESET) { Some((count + 1, true)) } else { (!is_prefix && is_at_end(after)).then_some((count, false)) }
        });
        let colors = codes(rest, is_color);
        match end {
            Some((count, is_reset)) if count > 0 => {
                if is_reset {
                    kept.extend(RESET);
                }
                rest = after(count);
            }
            None if colors > 0 => {
                kept.extend(after(colors - 1).iter().take(2));
                rest = after(colors);
            }
            // Nothing is found here, or nothing of no length
            _ => {
                kept.extend(rest.first());
                rest = rest.get(1..).unwrap_or_default();
            }
        }
    }
    kept
}

#[derive(Clone, Copy, PartialEq)]
struct State {
    color: u16,
    /// One bit for each of [`State::FORMATS`]
    formats: u8,
}

impl State {
    const FORMATS: [u8; 4] = *b"lmno";

    fn push(self, to: &mut Vec<u16>) {
        to.extend([SIGN, self.color]);
        for (bit, code) in Self::FORMATS.into_iter().enumerate() {
            if self.formats >> bit & 1 == 1 {
                to.extend([SIGN, code.into()]);
            }
        }
    }

    fn next(&mut self, code: u16, default: u16) {
        if let Some(bit) = Self::FORMATS.iter().position(|it| u16::from(*it) == code) {
            self.formats |= 1 << bit;
        } else {
            *self = Self { color: if code == u16::from(b'r') { default } else { code }, formats: 0 };
        }
    }
}

/// `removeUnusedColor`
fn without_unused(text: &[u16], default: u16, is_prefix: bool) -> Vec<u16> {
    let mut built = Vec::with_capacity(text.len());
    let mut shown = State { color: default, formats: 0 };
    let mut last = shown;
    let mut rest = without_useless(text, is_prefix).into_iter().peekable();
    while let Some(it) = rest.next() {
        match rest.peek() {
            Some(&code) if it == SIGN => {
                last.next(code, default);
                rest.next();
            }
            _ => {
                if last != shown {
                    last.push(&mut built);
                    shown = last;
                }
                built.push(it);
            }
        }
    }
    if is_prefix && last != shown {
        last.push(&mut built);
    }
    built
}
