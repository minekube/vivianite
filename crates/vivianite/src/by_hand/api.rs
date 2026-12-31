//! What no step has for itself

use crate::Error;

const SIGN: char = '\u{a7}';

/// `UNUSED_COLOR_PATTERN`: how many characters from here on a match has, and which of them are left. Everything before `§r` and before the
/// end has no use, and of colours in a row only the last one has.
fn unused(text: &[char]) -> Option<(usize, &[char])> {
    let row = |is: fn(char) -> bool| {
        let codes = text.as_chunks().0.iter();
        codes.take_while(|[sign, code]| *sign == SIGN && is(*code)).count()
    };
    let known = row(|it| matches!(it, '0'..='f' | 'k'..='o' | 'r'));
    let rest = text.get(known * 2..)?;
    // An end of a line that is the last one counts as the end too
    if matches!(rest, [] | ['\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'] | ['\r', '\n']) {
        return Some((known * 2, &[]));
    }
    let reset = (0..known).rfind(|it| text.get(it * 2 + 1) == Some(&'r')).map(|it| it + 1);
    let colors = Some(row(|it| matches!(it, '0'..='f'))).filter(|it| *it > 0);
    let end = reset.or(colors)? * 2;
    Some((end, text.get(end - 2..end)?))
}

/// Leaves out what doesn't change anything, and `last` where the text has it already
// Instead of: ChatUtil.removeUnusedColor/2 #4f5a43c3
pub(crate) fn remove_unused_color(legacy: Option<&str>, last: u8) -> Result<Option<String>, Error> {
    let Some(legacy) = legacy else { return Ok(None) };
    let mut last = char::from(last);
    let all: Vec<char> = legacy.chars().collect();
    let mut left = Vec::with_capacity(all.len());
    let mut place = 0;
    while let Some(rest) = all.get(place..).filter(|it| !it.is_empty()) {
        match unused(rest) {
            Some((length, kept)) if length > 0 => {
                left.extend_from_slice(kept);
                place += length;
            }
            _ => {
                left.extend(rest.first());
                place += 1;
            }
        }
    }
    let mut text = String::new();
    let mut left = left.into_iter().peekable();
    while let Some(it) = left.next() {
        match left.peek() {
            Some(&code) if it == SIGN => {
                left.next();
                if code != last {
                    text.extend([SIGN, code]);
                    last = code;
                }
            }
            _ => text.push(it),
        }
    }
    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_without_use() -> Result<(), Error> {
        let of = |text: &str| remove_unused_color(Some(text), b'8').map(Option::unwrap_or_default);
        assert_eq!(of("\u{a7}8a\u{a7}1\u{a7}2b\u{a7}l\u{a7}rc\u{a7}4\u{a7}l")?, "a\u{a7}2b\u{a7}rc");
        assert_eq!(of("\u{a7}l\u{a7}1\u{a7}2x\u{a7}")?, "\u{a7}l\u{a7}2x\u{a7}");
        assert_eq!(of("\u{a7}1\u{a7}l\n")?, "\n");
        Ok(())
    }
}
