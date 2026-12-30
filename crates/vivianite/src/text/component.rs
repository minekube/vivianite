//! What a text is made of, whatever version wrote it
// Ported from MCStructs: text.TextComponent, text.Style, text.TextFormatting, text.components.*, text.events.*, core.Identifier

use super::{Fault, Part};
use crate::Error;
use crate::java;
use crate::nbt::{Compound, Tag, Text};
use std::borrow::Cow;
use std::cell::Cell;
use std::sync::Arc;

/// `TextComponent`. A list of texts is its first one with the others as siblings.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Component {
    pub(crate) content: Content,
    pub(crate) style: Style,
    pub(crate) siblings: Vec<Component>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Content {
    Text(Text),
    Translation(Box<Translation>),
    Keybind(Text),
    Score(Box<Score>),
    Selector(Box<Selector>),
    Nbt(Box<Nbt>),
}

impl Default for Content {
    fn default() -> Self {
        Self::Text(Text::default())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Translation {
    pub(crate) key: Text,
    pub(crate) arguments: Vec<Argument>,
    pub(crate) fallback: Option<Text>,
}

/// What stands for a `%s`, any value of Java
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Argument {
    /// Old versions make this of an empty list
    Null,
    Bool(bool),
    /// A tag with a number
    Number(Tag),
    Text(Text),
    Component(Component),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Score {
    pub(crate) name: Text,
    pub(crate) objective: Text,
    pub(crate) value: Option<Text>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Selector {
    pub(crate) selector: Text,
    pub(crate) separator: Option<Component>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Nbt {
    pub(crate) path: Text,
    pub(crate) interpret: bool,
    pub(crate) separator: Option<Component>,
    pub(crate) source: Source,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Source {
    Entity(Text),
    Block(Text),
    Storage(Identifier),
}

/// `key:value`, with nothing in it that an identifier can't have
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Identifier(Arc<str>);

impl Identifier {
    pub(crate) fn of(text: &str) -> Part<Self> {
        let (key, value) = match text.split_once(':') {
            None | Some(("", _)) => ("minecraft", text.strip_prefix(':').unwrap_or(text)),
            Some(parts) => parts,
        };
        let is_plain = |it: u8| matches!(it, b'_' | b'-' | b'a'..=b'z' | b'0'..=b'9' | b'.');
        if key.bytes().all(is_plain) && value.bytes().all(|it| is_plain(it) || it == b'/') {
            Ok(Self(format!("{key}:{value}").into()))
        } else {
            Err(Fault::Thrown)
        }
    }

    pub(crate) fn of_text(text: &Text) -> Part<Self> {
        Self::of(text.as_str().ok_or(Fault::Thrown)?)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Everything that isn't said is up to what the text is in
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Style {
    pub(crate) color: Option<Color>,
    pub(crate) shadow_color: Option<i32>,
    pub(crate) obfuscated: Option<bool>,
    pub(crate) bold: Option<bool>,
    pub(crate) strikethrough: Option<bool>,
    pub(crate) underlined: Option<bool>,
    pub(crate) italic: Option<bool>,
    /// Texts share these with what is in them
    pub(crate) click: Option<Arc<Click>>,
    pub(crate) hover: Option<Arc<Hover>>,
    pub(crate) insertion: Option<Arc<Text>>,
    pub(crate) font: Option<Identifier>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Color {
    /// The place in [COLORS]
    Named(u8),
    Rgb(u32),
}

pub(crate) const COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

impl Color {
    pub(crate) const WHITE: Self = Self::Named(15);

    /// `TextFormatting.serialize`
    pub(crate) fn text(self) -> Cow<'static, str> {
        match self {
            Self::Named(place) => COLORS.get(usize::from(place)).copied().unwrap_or_default().into(),
            Self::Rgb(value) => format!("#{value:06x}").into(),
        }
    }
}

/// `TextFormatting`: a color or something else that a code after a `§` can say
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Formatting {
    Color(Color),
    Obfuscated,
    Bold,
    Strikethrough,
    Underline,
    Italic,
    Reset,
}

const FORMATTINGS: [(&str, Formatting); 6] = [
    ("obfuscated", Formatting::Obfuscated),
    ("bold", Formatting::Bold),
    ("strikethrough", Formatting::Strikethrough),
    ("underline", Formatting::Underline),
    ("italic", Formatting::Italic),
    ("reset", Formatting::Reset),
];

impl Formatting {
    /// `TextFormatting.getByName`
    pub(crate) fn by_name(name: &Text) -> Option<Self> {
        let name = java::lower_case(name.as_str()?);
        let color = COLORS.iter().zip(0..).find(|it| *it.0 == name).map(|it| Self::Color(Color::Named(it.1)));
        color.or_else(|| FORMATTINGS.iter().find(|it| it.0 == name).map(|it| it.1))
    }

    /// `TextFormatting.parse`, which also knows `#` and a number
    pub(crate) fn parse(text: &Text) -> Option<Self> {
        match text.as_str()?.strip_prefix('#') {
            Some(digits) => i32::from_str_radix(digits, 16).ok().map(|it| Self::Color(Color::Rgb(it as u32 & 0xFF_FF_FF))),
            None => Self::by_name(text),
        }
    }
}

impl Style {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// `equals`, which doesn't look into what is shared
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        fn is_shared<T>(one: &Option<Arc<T>>, other: &Option<Arc<T>>) -> bool {
            matches!((one, other), (Some(one), Some(other)) if Arc::ptr_eq(one, other))
        }
        let plain = |it: &Self| (it.color, it.shadow_color, it.obfuscated, it.bold, it.strikethrough, it.underlined, it.italic);
        plain(self) == plain(other)
            && self.font == other.font
            && self.insertion == other.insertion
            && (is_shared(&self.click, &other.click) || self.click == other.click)
            && (is_shared(&self.hover, &other.hover) || self.hover == other.hover)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Click {
    pub(crate) action: ClickAction,
    /// What is opened, typed in, copied, or the number of a page
    pub(crate) value: Text,
}

impl Click {
    pub(crate) fn new(action: ClickAction, value: Text) -> Self {
        // Java makes a number of a page if it can
        let page = value.as_str().filter(|_| action == ClickAction::ChangePage).and_then(|it| it.parse::<i32>().ok());
        Self { action, value: page.map_or(value, |it| it.to_string().into()) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClickAction {
    OpenUrl,
    OpenFile,
    RunCommand,
    TwitchUserInfo,
    SuggestCommand,
    ChangePage,
    CopyToClipboard,
}

impl ClickAction {
    pub(crate) const ALL: [(&str, Self); 7] = [
        ("open_url", Self::OpenUrl),
        ("open_file", Self::OpenFile),
        ("run_command", Self::RunCommand),
        ("twitch_user_info", Self::TwitchUserInfo),
        ("suggest_command", Self::SuggestCommand),
        ("change_page", Self::ChangePage),
        ("copy_to_clipboard", Self::CopyToClipboard),
    ];

    pub(crate) fn name(self) -> &'static str {
        Self::ALL.iter().find(|it| it.1 == self).map_or("", |it| it.0)
    }

    pub(crate) fn by_name(name: &Text) -> Option<Self> {
        Self::ALL.iter().find(|it| *name == it.0).map(|it| it.1)
    }

    /// Whether a server can send it
    pub(crate) fn is_user_definable(self) -> bool {
        !matches!(self, Self::OpenFile | Self::TwitchUserInfo)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Hover {
    /// Nothing if it came as an empty list or a null
    Text(Option<Component>),
    Achievement(Text),
    Item(Item),
    /// SNBT
    LegacyItem(Text),
    Entity(Entity),
    /// A text with SNBT
    LegacyEntity(Component),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    pub(crate) id: Identifier,
    pub(crate) count: i32,
    /// The components since 1.20.5
    pub(crate) tag: Option<Compound>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entity {
    pub(crate) kind: Identifier,
    pub(crate) id: u128,
    pub(crate) name: Option<Component>,
}

impl From<Text> for Component {
    fn from(text: Text) -> Self {
        Content::Text(text).into()
    }
}

impl From<Content> for Component {
    fn from(content: Content) -> Self {
        Self { content, style: Style::default(), siblings: Vec::new() }
    }
}

impl Component {
    /// `tryCollapse`: only a text and nothing else
    pub(crate) fn as_plain(&self) -> Option<&Text> {
        match &self.content {
            Content::Text(text) if self.siblings.is_empty() && self.style.is_empty() => Some(text),
            _ => None,
        }
    }

    /// `asUnformattedString`
    pub fn to_plain(&self) -> Result<Text, Error> {
        Ok(self.plain_text(None)?)
    }

    /// What has counted translations before can be given, and then counts on.
    pub(crate) fn plain_text(&self, counter: Option<&Counter>) -> Part<Text> {
        let mut plain = Plain { bytes: Vec::new(), units: 0, counter };
        plain.visit(self, &mut counter.and_then(Cell::get))?;
        Ok(Text::from_bytes(plain.bytes))
    }
}

/// How many parts of translations were looked at so far, once there was one. Via limits them, as they can multiply.
pub(crate) type Counter = Cell<Option<u32>>;

const MAX_PARTS: u32 = 32;
/// In UTF-16 units
pub(crate) const MAX_PLAIN_TEXT: usize = 65_535;

struct Plain<'a> {
    bytes: Vec<u8>,
    units: usize,
    counter: Option<&'a Counter>,
}

impl Plain<'_> {
    fn count(&self, parts: Option<u32>) {
        if let Some(counter) = self.counter {
            counter.set(parts);
        }
    }

    fn push(&mut self, bytes: &Text, parts: &mut Option<u32>) -> Part<()> {
        if let Some(count) = parts {
            let is_too_much = *count > MAX_PARTS;
            *count += 1;
            self.count(*parts);
            if is_too_much {
                return Err(Fault::Thrown);
            }
        }
        self.units += bytes.utf16_len();
        if self.units > MAX_PLAIN_TEXT {
            return Err(Fault::Thrown);
        }
        self.bytes.extend_from_slice(bytes.as_bytes());
        Ok(())
    }

    /// Translations in each other each count at least once, so there can't be many
    fn visit(&mut self, component: &Component, parts: &mut Option<u32>) -> Part<()> {
        match &component.content {
            Content::Text(text) | Content::Keybind(text) => self.push(text, parts)?,
            Content::Selector(selector) => self.push(&selector.selector, parts)?,
            Content::Nbt(_) => self.push(&Text::default(), parts)?,
            Content::Score(score) => match &score.value {
                Some(value) => self.push(value, parts)?,
                None => {
                    self.push(&Text::default(), parts)?;
                    return Err(Fault::Thrown);
                }
            },
            Content::Translation(translation) => {
                let mut own = Some(0);
                let parts = if parts.is_some() { &mut *parts } else { &mut own };
                self.count(*parts);
                let pieces = translation.pieces(translation.fallback.as_ref())?;
                self.push(&Text::default(), parts)?;
                for piece in pieces {
                    match piece {
                        Piece::Text(text) => self.push(&text, parts)?,
                        Piece::Component(component) => self.visit(component, parts)?,
                    }
                }
            }
        }
        component.siblings.iter().try_for_each(|it| self.visit(it, parts))
    }
}

/// A part of a translation, after what stands for a `%s` is put in
pub(crate) enum Piece<'a> {
    Text(Text),
    Component(&'a Component),
}

/// A text for a key, if there is one
pub type Translator<'a> = dyn Fn(&Text) -> Option<Text> + 'a;

impl Translation {
    /// `resolveIntoComponents`, of the key if there is no text for it
    pub(crate) fn pieces(&self, text: Option<&Text>) -> Part<Vec<Piece<'_>>> {
        let text = text.unwrap_or(&self.key).as_bytes();
        let mut pieces = Vec::new();
        let mut next_argument = 0;
        let (mut start, mut at) = (0, 0);
        let literal = |from: usize, to: usize, pieces: &mut Vec<Piece<'_>>| -> Part<()> {
            if from < to {
                pieces.push(Piece::Text(format(text.get(from..to).unwrap_or_default())?));
            }
            Ok(())
        };
        while let Some(found) = text.get(at..).and_then(|it| it.iter().position(|it| *it == b'%')) {
            at += found;
            let Some((length, number, kind)) = placeholder(text.get(at + 1..).unwrap_or_default()) else {
                at += 1;
                continue;
            };
            literal(start, at, &mut pieces)?;
            at += 1 + length;
            start = at;
            if kind == Some(b'%') && number.is_none() {
                pieces.push(Piece::Text("%".into()));
                continue;
            }
            if kind != Some(b's') {
                return Err(Fault::Thrown);
            }
            let index = match number {
                None => {
                    next_argument += 1;
                    next_argument - 1
                }
                // There is no argument 0
                Some(number) => number.parse::<i32>().ok().and_then(|it| usize::try_from(it - 1).ok()).ok_or(Fault::Thrown)?,
            };
            if let Some(argument) = self.arguments.get(index) {
                pieces.push(match argument {
                    Argument::Component(component) => Piece::Component(component),
                    other => Piece::Text(other.text()?),
                });
            }
        }
        literal(start, text.len(), &mut pieces)?;
        Ok(pieces)
    }
}

impl Argument {
    /// `String.valueOf`, only for what is no component
    pub(crate) fn text(&self) -> Part<Text> {
        Ok(match self {
            Self::Null => "null".into(),
            Self::Bool(it) => if *it { "true" } else { "false" }.into(),
            Self::Number(it) => java::value_text(it).map_err(|_| Fault::Thrown)?.into(),
            Self::Text(it) => it.clone(),
            Self::Component(_) => return Err(Fault::Thrown),
        })
    }
}

/// What the pattern `(?:(\d+)\$)?([A-Za-z%]|$)` finds after a `%`: how long it is, the number, and the letter or the end of the text
fn placeholder(rest: &[u8]) -> Option<(usize, Option<&str>, Option<u8>)> {
    let digits = rest.iter().take_while(|it| it.is_ascii_digit()).count();
    let with_number = digits > 0 && rest.get(digits) == Some(&b'$');
    let at = if with_number { digits + 1 } else { 0 };
    let number = rest.get(..digits).filter(|_| with_number).and_then(|it| std::str::from_utf8(it).ok());
    match rest.get(at..).unwrap_or_default() {
        [kind @ (b'A'..=b'Z' | b'a'..=b'z' | b'%'), ..] => Some((at + 1, number, Some(*kind))),
        // `$` is also in front of the last end of a line
        [] | [b'\n' | b'\r'] | [b'\r', b'\n'] | [0xC2, 0x85] | [0xE2, 0x80, 0xA8 | 0xA9] => Some((at, number, None)),
        _ => None,
    }
}

/// `String.format` without arguments, of what the pattern above has left. So only a `%` that is filled up with spaces can be right.
fn format(literal: &[u8]) -> Part<Text> {
    let mut output = Vec::with_capacity(literal.len());
    let mut rest = literal;
    while let Some(at) = rest.iter().position(|it| *it == b'%') {
        output.extend_from_slice(rest.get(..at).unwrap_or_default());
        rest = rest.get(at + 1..).unwrap_or_default();
        let digits = |text: &[u8]| text.iter().take_while(|it| it.is_ascii_digit()).count();
        // Which argument it would be, a number without a 0 in front
        let number = digits(rest);
        if number > 0 && rest.first() != Some(&b'0') && rest.get(number) == Some(&b'$') {
            rest = rest.get(number + 1..).unwrap_or_default();
        }
        let is_left = rest.first() == Some(&b'-');
        if is_left {
            rest = rest.get(1..).unwrap_or_default();
        }
        let length = digits(rest);
        let (width, after) = rest.split_at_checked(length).unwrap_or_default();
        if width.first() == Some(&b'0') || after.first() != Some(&b'%') || is_left && width.is_empty() {
            return Err(Fault::Thrown);
        }
        rest = after.get(1..).unwrap_or_default();
        let width = std::str::from_utf8(width).ok().filter(|it| !it.is_empty()).map_or(Ok(1), str::parse::<i32>);
        let width = width.ok().and_then(|it| usize::try_from(it).ok()).ok_or(Fault::Thrown)?;
        // Java would make it, but nothing can show so much
        if width > MAX_PLAIN_TEXT {
            return Err(Fault::Limit);
        }
        let spaces = std::iter::repeat_n(b' ', width.saturating_sub(1));
        if is_left {
            output.push(b'%');
            output.extend(spaces);
        } else {
            output.extend(spaces);
            output.push(b'%');
        }
    }
    output.extend_from_slice(rest);
    Ok(Text::from_bytes(output))
}
