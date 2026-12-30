//! Texts as they were before JSON: a `§` and a letter for each style
// Ported from MCStructs: text.stringformat.StringFormat, text.stringformat.matcher.VanillaStringFormat,
// text.stringformat.matcher.VoidVanillaStringFormat, text.stringformat.matcher.PrioritizingStringFormat

use super::component::*;
use super::{Fault, Part};
use crate::Error;
use crate::nbt::Text;

/// The letters of [COLORS], and of the others in the order that they are written in
const COLOR_CODES: &[u8; 16] = b"0123456789abcdef";
const SECTION: &str = "§";

fn by_code(code: u8) -> Option<Formatting> {
    if let Some((_, place)) = COLOR_CODES.iter().zip(0..).find(|it| *it.0 == code) {
        return Some(Formatting::Color(Color::Named(place)));
    }
    Some(match code {
        b'k' => Formatting::Obfuscated,
        b'l' => Formatting::Bold,
        b'm' => Formatting::Strikethrough,
        b'n' => Formatting::Underline,
        b'o' => Formatting::Italic,
        b'r' => Formatting::Reset,
        _ => return None,
    })
}

/// How many bytes the first character has
fn first_length(text: &[u8]) -> usize {
    match text.first() {
        None => 0,
        Some(0..0xC0) => 1,
        Some(0xC0..0xE0) => 2,
        Some(0xE0..0xF0) => 3,
        Some(_) => 4,
    }
}

impl Component {
    /// `StringFormat.vanilla().fromString` where colors reset all else, and unknown codes are white
    pub fn of_legacy(text: &Text) -> Self {
        let mut parts = Vec::new();
        let mut style = Style::default();
        let mut current = Vec::new();
        let mut end = |current: &mut Vec<u8>, style: &Style| {
            if !current.is_empty() {
                let content = Content::Text(Text::from_bytes(std::mem::take(current)));
                parts.push(Self { content, style: style.clone(), siblings: Vec::new() });
            }
        };
        let mut rest = text.as_bytes();
        while let Some(at) = rest.windows(SECTION.len()).position(|it| it == SECTION.as_bytes()) {
            current.extend_from_slice(rest.get(..at).unwrap_or_default());
            rest = rest.get(at + SECTION.len()..).unwrap_or_default();
            end(&mut current, &style);
            let formatting = rest.first().copied().and_then(by_code);
            let (code, after) = rest.split_at_checked(first_length(rest)).unwrap_or_default();
            rest = after;
            if let [_, _, third, fourth] = code {
                // Java takes only the first half of the pair, so the other one is the next letter
                current.extend_from_slice(&[0xED, 0xB0 | third & 0x0F, *fourth]);
            }
            let formatting = formatting.unwrap_or(Formatting::Color(Color::WHITE));
            if matches!(formatting, Formatting::Color(_) | Formatting::Reset) {
                style = Style::default();
            }
            style.set(Some(formatting));
        }
        current.extend_from_slice(rest);
        end(&mut current, &style);
        match <[Self; 1]>::try_from(parts) {
            Ok([only]) => only,
            Err(siblings) => Self { siblings, ..Self::default() },
        }
    }

    /// `asLegacyFormatString`, after `TextUtils.setTranslator`
    pub fn to_legacy(&self, translator: &Translator<'_>) -> Result<Text, Error> {
        let mut writer = Writer { output: Vec::new(), units: 0, last: None, parts: 1, translator };
        match &self.content {
            // Its siblings are lost here
            Content::Translation(it) => {
                let pieces = it.pieces(translator(&it.key).as_ref().or(it.fallback.as_ref()))?;
                pieces.iter().try_for_each(|it| writer.piece(it, &self.style))?;
            }
            _ => writer.write(self, self.style.clone())?,
        }
        Ok(Text::from_bytes(writer.output))
    }
}

struct Writer<'a> {
    output: Vec<u8>,
    /// How long it is in UTF-16
    units: usize,
    last: Option<Style>,
    /// How many parts of translations there were
    parts: usize,
    translator: &'a Translator<'a>,
}

impl Writer<'_> {
    fn push(&mut self, text: &Text) -> Part<()> {
        self.units += text.utf16_len();
        if self.units > MAX_PLAIN_TEXT {
            return Err(Fault::Thrown);
        }
        self.output.extend_from_slice(text.as_bytes());
        Ok(())
    }

    fn code(&mut self, code: u8) {
        self.units += 2;
        self.output.extend_from_slice(SECTION.as_bytes());
        self.output.push(code);
    }

    fn piece(&mut self, piece: &Piece<'_>, parent: &Style) -> Part<()> {
        match piece {
            Piece::Text(it) => self.text(it, parent.clone()),
            Piece::Component(it) => self.child(it, parent),
        }
    }

    fn child(&mut self, component: &Component, parent: &Style) -> Part<()> {
        let mut style = component.style.clone();
        style.inherit(parent);
        self.write(component, style)
    }

    /// The style is the whole one
    fn write(&mut self, component: &Component, style: Style) -> Part<()> {
        match &component.content {
            Content::Translation(it) => {
                // The fallback is lost in the copy that Java makes first
                let pieces = it.pieces((self.translator)(&it.key).as_ref())?;
                self.parts += pieces.len();
                if self.parts > 32 {
                    return Err(Fault::Thrown);
                }
                pieces.iter().try_for_each(|it| self.piece(it, &style))?;
            }
            Content::Text(it) => self.text(it, style.clone())?,
            Content::Selector(it) => self.text(&it.selector, style.clone())?,
            Content::Keybind(it) => self.text((self.translator)(it).as_ref().unwrap_or(it), style.clone())?,
            Content::Score(it) => self.text(it.value.as_ref().ok_or(Fault::Thrown)?, style.clone())?,
            Content::Nbt(_) => {}
        }
        component.siblings.iter().try_for_each(|it| self.child(it, &style))
    }

    fn text(&mut self, text: &Text, style: Style) -> Part<()> {
        if text.is_empty() {
            return Ok(());
        }
        if self.last.as_ref().is_none_or(|last| !last.is_same(&style)) {
            let flags =
                [(b'k', style.obfuscated), (b'l', style.bold), (b'm', style.strikethrough), (b'n', style.underlined), (b'o', style.italic)];
            if style.color.is_none() && self.last.as_ref().is_some_and(|it| !it.is_empty()) {
                self.code(b'r');
            }
            if let Some(Color::Named(place)) = style.color {
                COLOR_CODES.get(usize::from(place)).into_iter().for_each(|it| self.code(*it));
            }
            flags.into_iter().filter(|it| it.1 == Some(true)).for_each(|it| self.code(it.0));
            self.last = Some(style);
        }
        self.push(text)
    }
}
