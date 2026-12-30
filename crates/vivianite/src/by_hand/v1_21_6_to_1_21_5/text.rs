//! Texts as objects, which ViaBackwards takes apart and puts together again to show them in an inventory.
//!
//! This is the part of the library MCStructs (MIT, Lenni0451) that `ChatUtil` needs: the codec of 1.21.6 between NBT and a text. What it
//! doesn't know is an error, and what it writes stands in the order of a `HashMap`.
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/utils/ChatUtil.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/util/SerializerVersion.java

use super::storage::size_of;
use super::uri;
use crate::java::{Hash, tag_to_byte};
use crate::key::Key;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::{Error, ErrorKind};
use std::rc::Rc;

/// A text that the library doesn't understand, where Java throws
const NO_TEXT: ErrorKind = ErrorKind::Malformed("a text");

/// So many tags are looked at for one text. Java tries kinds of text one after the other, which takes twice as long with each level.
const MAX_STEPS: u32 = 1 << 18;
/// Java has its stack for that
const MAX_DEPTH: u32 = 100;

/// `TextComponent`
#[derive(Debug, Clone)]
struct Component {
    content: Content,
    siblings: Vec<Component>,
    style: Style,
}

#[derive(Debug, Clone)]
enum Content {
    Text(Text),
    Translation { key: Text, fallback: Option<Text>, with: Vec<Argument> },
    Keybind(Text),
    Score { name: Text, objective: Text },
    Selector { selector: Text, separator: Option<Box<Component>> },
    Nbt { path: Text, interpret: bool, separator: Option<Box<Component>>, source: (&'static str, Text) },
}

/// An argument of a translation
#[derive(Debug, Clone)]
enum Argument {
    /// A number or a string
    Value(Tag),
    Text(Component),
}

#[derive(Debug, Clone, Default)]
struct Style {
    color: Option<Text>,
    shadow_color: Option<i32>,
    /// By [FLAGS]
    flags: [Option<bool>; 5],
    click_event: Option<Rc<Event>>,
    hover_event: Option<Rc<Event>>,
    insertion: Option<Text>,
    font: Option<Text>,
}

const FLAGS: [&str; 5] = ["obfuscated", "bold", "strikethrough", "underlined", "italic"];
const ITALIC: usize = 4;

/// What happens on a click or under the mouse. Nothing here asks for its parts, so it is what is written for it.
#[derive(Debug)]
struct Event {
    tag: Tag,
    /// Many parts of a text can have the same one
    size: usize,
}

/// The events of all lines of a text together take this many bytes
const MAX_EVENTS: usize = 8 << 20;

/// Colours, and formats, which this library takes for colours too
const FORMATTINGS: [&str; 22] = [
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
    "obfuscated",
    "bold",
    "strikethrough",
    "underline",
    "italic",
    "reset",
];

// Reading

struct Reader {
    steps: u32,
    depth: u32,
}

fn invalid<T>() -> Result<T, Error> {
    Err(NO_TEXT.into())
}

fn string(tag: &Tag) -> Result<Text, Error> {
    tag.as_text().cloned().ok_or_else(|| NO_TEXT.into())
}

/// A field that has to be there
fn required<'a>(map: &'a Compound, name: &str) -> Result<&'a Tag, Error> {
    map.get(name).ok_or_else(|| NO_TEXT.into())
}

/// `NbtConverter_v1_20_3.asList`
fn list(tag: &Tag) -> Result<Vec<Tag>, Error> {
    Ok(match tag {
        Tag::List(list) if list.kind() == Some(TagKind::Compound) => {
            list.tags().iter().map(|it| wrapped(it).unwrap_or(it).clone()).collect()
        }
        Tag::List(list) => list.tags().to_vec(),
        Tag::ByteArray(all) => all.iter().map(|it| Tag::Byte(*it as i8)).collect(),
        Tag::IntArray(all) => all.iter().map(|it| Tag::Int(*it)).collect(),
        Tag::LongArray(all) => all.iter().map(|it| Tag::Long(*it)).collect(),
        _ => return invalid(),
    })
}

/// What is in a compound that stands for something else in a list
fn wrapped(tag: &Tag) -> Option<&Tag> {
    tag.as_compound().filter(|it| it.len() == 1)?.get("")
}

fn identifier(tag: &Tag) -> Result<Text, Error> {
    let text = string(tag)?;
    let key = Key::parse(text.as_str().ok_or(NO_TEXT)?)?;
    Ok((&*format!("{}:{}", key.namespace, key.path)).into())
}

fn color(tag: &Tag) -> Result<Text, Error> {
    let text = string(tag)?;
    let name = text.as_str().ok_or(NO_TEXT)?;
    if let Some(number) = name.strip_prefix('#') {
        let number = i32::from_str_radix(number, 16).map_err(|_| NO_TEXT)?;
        return Ok((&*format!("#{:06x}", number & 0xFF_FF_FF)).into());
    }
    let name = name.to_lowercase();
    FORMATTINGS.into_iter().find(|it| *it == name).map(Text::from).ok_or_else(|| NO_TEXT.into())
}

/// `ARGB_COLOR`
fn argb(tag: &Tag) -> Result<i32, Error> {
    if let Some(number) = tag.as_i32() {
        return Ok(number);
    }
    let parts = list(tag)?;
    let [red, green, blue, alpha] = parts.as_slice() else { return invalid() };
    let part = |tag: &Tag| tag.as_i32().map(|_| (crate::java::tag_to_float(tag) * 255.0) as i32).ok_or(NO_TEXT);
    let (red, green, blue) = (part(red)?, part(green)?, part(blue)?);
    Ok(part(alpha)?.wrapping_shl(24) | red.wrapping_shl(16) | green.wrapping_shl(8) | blue)
}

fn boolean(tag: &Tag) -> Result<bool, Error> {
    tag.as_i32().map(|_| tag_to_byte(tag) != 0).ok_or_else(|| NO_TEXT.into())
}

/// `CHAT_STRING`
fn chat_string(tag: &Tag) -> Result<Tag, Error> {
    let is_illegal = |it: u16| it == 0xA7 || it < 0x20 || it == 0x7F;
    if string(tag)?.units().any(is_illegal) { invalid() } else { Ok(tag.clone()) }
}

fn number_in(tag: &Tag, min: i32, max: i32) -> Result<Tag, Error> {
    tag.as_i32().filter(|it| (min..=max).contains(it)).map(Tag::Int).ok_or_else(|| NO_TEXT.into())
}

/// `LENIENT_UUID`, as it is written: four numbers
fn uuid(tag: &Tag) -> Result<Tag, Error> {
    if let Tag::String(text) = tag {
        let text = text.as_str().filter(|it| it.len() <= 36).ok_or(NO_TEXT)?;
        let parts: Vec<_> = text.split('-').collect();
        let [a, b, c, d, e] = parts.as_slice() else { return invalid() };
        let part = |text: &str, bits: u32| {
            let number = i64::from_str_radix(text, 16).map_err(|_| NO_TEXT)?;
            Ok::<_, ErrorKind>(u128::from(number.cast_unsigned() & ((1 << bits) - 1)))
        };
        let uuid = part(a, 32)? << 96 | part(b, 16)? << 80 | part(c, 16)? << 64 | part(d, 16)? << 48 | part(e, 48)?;
        return Ok(Tag::IntArray([96, 64, 32, 0].map(|it| (uuid >> it) as u32 as i32).into()));
    }
    let parts = list(tag)?.iter().map(Tag::as_i32).collect::<Option<Box<[i32]>>>();
    parts.filter(|it| it.len() == 4).map(Tag::IntArray).ok_or_else(|| NO_TEXT.into())
}

impl Reader {
    /// `TextCodecs_v1_21_6.TEXT`
    fn text(&mut self, tag: &Tag) -> Result<Component, Error> {
        self.steps = self.steps.checked_sub(1).ok_or(ErrorKind::Limit("the parts of a text"))?;
        self.depth = self.depth.checked_sub(1).ok_or(ErrorKind::Limit("the depth of a text"))?;
        let text = self.text_in(tag);
        self.depth += 1;
        text
    }

    fn text_in(&mut self, tag: &Tag) -> Result<Component, Error> {
        match tag {
            Tag::String(text) => Ok(Component::new(Content::Text(text.clone()))),
            Tag::Compound(map) => self.component(map),
            _ => {
                let mut all = self.texts(tag)?.into_iter();
                let mut first = all.next().ok_or(NO_TEXT)?;
                first.siblings.extend(all);
                Ok(first)
            }
        }
    }

    /// `nonEmptyList`
    fn texts(&mut self, tag: &Tag) -> Result<Vec<Component>, Error> {
        let all = list(tag)?;
        if all.is_empty() {
            return invalid();
        }
        all.iter().map(|it| self.text(it)).collect()
    }

    fn optional_text(&mut self, map: &Compound, name: &str) -> Result<Option<Box<Component>>, Error> {
        map.get(name).map(|it| self.text(it).map(Box::new)).transpose()
    }

    fn component(&mut self, map: &Compound) -> Result<Component, Error> {
        let content = self.content(map)?;
        let siblings = map.get("extra").map(|it| self.texts(it)).transpose()?.unwrap_or_default();
        Ok(Component { content, siblings, style: self.style(map)? })
    }

    /// With a type it has to be of that, otherwise it is the first kind that fits
    fn content(&mut self, map: &Compound) -> Result<Content, Error> {
        const TYPES: [&str; 6] = ["text", "translatable", "keybind", "score", "selector", "nbt"];
        if let Some(of) = map.get("type") {
            let of = string(of)?;
            let known = TYPES.into_iter().find(|it| of == *it).ok_or(NO_TEXT)?;
            return self.content_of(known, map);
        }
        for of in TYPES {
            match self.content_of(of, map) {
                Err(error) if matches!(error.kind(), ErrorKind::Limit(_)) => return Err(error),
                Err(_) => {}
                found => return found,
            }
        }
        invalid()
    }

    fn content_of(&mut self, of: &str, map: &Compound) -> Result<Content, Error> {
        Ok(match of {
            "text" => Content::Text(string(required(map, "text")?)?),
            "translatable" => Content::Translation {
                key: string(required(map, "translate")?)?,
                fallback: map.get("fallback").and_then(Tag::as_text).cloned(),
                with: map.get("with").map(|it| self.arguments(it)).transpose()?.unwrap_or_default(),
            },
            "keybind" => Content::Keybind(string(required(map, "keybind")?)?),
            "score" => {
                let score = required(map, "score")?.as_compound().ok_or(NO_TEXT)?;
                Content::Score { name: string(required(score, "name")?)?, objective: string(required(score, "objective")?)? }
            }
            "selector" => {
                Content::Selector { selector: string(required(map, "selector")?)?, separator: self.optional_text(map, "separator")? }
            }
            _ => {
                let path = string(required(map, "nbt")?)?;
                let interpret = map.get("interpret").is_some_and(|it| boolean(it).unwrap_or_default());
                let separator = match self.optional_text(map, "separator") {
                    Err(error) if matches!(error.kind(), ErrorKind::Limit(_)) => return Err(error),
                    separator => separator.unwrap_or_default(),
                };
                Content::Nbt { path, interpret, separator, source: source(map)? }
            }
        })
    }

    fn arguments(&mut self, tag: &Tag) -> Result<Vec<Argument>, Error> {
        let argument = |it: Tag| match it {
            Tag::Compound(_) | Tag::List(_) | Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_) => {
                self.text(&it).map(Argument::Text)
            }
            value => Ok(Argument::Value(value)),
        };
        list(tag)?.into_iter().map(argument).collect()
    }

    fn style(&mut self, map: &Compound) -> Result<Style, Error> {
        let mut flags = [None; 5];
        for (flag, name) in flags.iter_mut().zip(FLAGS) {
            *flag = map.get(name).map(boolean).transpose()?;
        }
        Ok(Style {
            color: map.get("color").map(color).transpose()?,
            shadow_color: map.get("shadow_color").map(argb).transpose()?,
            flags,
            click_event: map.get("click_event").map(|it| click_event(it).map(Rc::new)).transpose()?,
            hover_event: map.get("hover_event").map(|it| self.hover_event(it).map(Rc::new)).transpose()?,
            insertion: map.get("insertion").map(string).transpose()?,
            font: map.get("font").map(identifier).transpose()?,
        })
    }

    fn hover_event(&mut self, tag: &Tag) -> Result<Event, Error> {
        let map = tag.as_compound().ok_or(NO_TEXT)?;
        let action = string(required(map, "action")?)?;
        Ok(match action.as_str() {
            Some("show_text") => Event::new("show_text", vec![("value", self.text(required(map, "value")?)?.write())]),
            Some("show_item") => {
                let id = Tag::String(identifier(required(map, "id")?)?);
                let count = map.get("count").map_or(Ok(Tag::Int(1)), |it| number_in(it, 1, 99))?;
                let mut fields = vec![("id", id), ("count", count)];
                if let Some(components) = map.get("components") {
                    components.as_compound().ok_or(NO_TEXT)?;
                    fields.push(("components", components.clone()));
                }
                Event::new("show_item", fields)
            }
            Some("show_entity") => {
                let id = Tag::String(identifier(required(map, "id")?)?);
                let mut fields = vec![("id", id), ("uuid", uuid(required(map, "uuid")?)?)];
                if let Some(name) = map.get("name") {
                    fields.push(("name", self.text(name)?.write()));
                }
                Event::new("show_entity", fields)
            }
            _ => return invalid(),
        })
    }
}

fn source(map: &Compound) -> Result<(&'static str, Text), Error> {
    const SOURCES: [&str; 3] = ["entity", "block", "storage"];
    let read = |name: &'static str| {
        let tag = required(map, name)?;
        Ok((name, if name == "storage" { identifier(tag)? } else { string(tag)? }))
    };
    if let Some(of) = map.get("source") {
        let of = string(of)?;
        return read(SOURCES.into_iter().find(|it| of == *it).ok_or(NO_TEXT)?);
    }
    SOURCES.into_iter().find_map(|it| read(it).ok()).ok_or_else(|| NO_TEXT.into())
}

/// Java forgets `show_dialog` and `custom` in its list, so a text with one of them is an error if nobody has replaced it before
fn click_event(tag: &Tag) -> Result<Event, Error> {
    let map = tag.as_compound().ok_or(NO_TEXT)?;
    let action = string(required(map, "action")?)?;
    let (action, name, value) = match action.as_str() {
        Some("open_url") => {
            let url = required(map, "url")?;
            if !uri::is_web(&string(url)?) {
                return invalid();
            }
            ("open_url", "url", url.clone())
        }
        Some("run_command") => ("run_command", "command", chat_string(required(map, "command")?)?),
        Some("suggest_command") => ("suggest_command", "command", chat_string(required(map, "command")?)?),
        Some("change_page") => ("change_page", "page", number_in(required(map, "page")?, 1, i32::MAX)?),
        Some("copy_to_clipboard") => ("copy_to_clipboard", "value", Tag::String(string(required(map, "value")?)?)),
        _ => return invalid(),
    };
    Ok(Event::new(action, vec![(name, value)]))
}

fn read(tag: &Tag) -> Result<Component, Error> {
    Reader { steps: MAX_STEPS, depth: MAX_DEPTH }.text(tag)
}

// Writing

/// What goes into a `HashMap`, one after the other
type Fields = Vec<(&'static str, Tag)>;

/// `createMergedMap`: in the order in which a `HashMap` has them
fn merged(mut fields: Fields) -> Tag {
    let mut size = 16_usize;
    while fields.len() > size / 4 * 3 {
        size *= 2;
    }
    fields.sort_by_key(|(name, _)| {
        let hash = String::from(*name).hash();
        (hash ^ hash >> 16) as usize & (size - 1)
    });
    Tag::Compound(fields.into_iter().collect())
}

/// `NbtConverter_v1_21_5.mergeList`. Java compares the tags where it means their types, so only equal ones stand in a list as they are.
fn list_of(tags: Vec<Tag>) -> Tag {
    let mut rest = tags.iter();
    let first = rest.next();
    if rest.all(|it| Some(it) == first) {
        return Tag::List(List::from_tags(tags));
    }
    let wrap = |tag: Tag| match tag {
        tag @ Tag::Compound(_) if wrapped(&tag).is_none() => tag,
        tag => Tag::Compound([("", tag)].into_iter().collect()),
    };
    Tag::List(List::from_tags(tags.into_iter().map(wrap).collect()))
}

impl Event {
    fn new(action: &str, mut fields: Fields) -> Self {
        fields.push(("action", Tag::String(action.into())));
        let tag = merged(fields);
        Self { size: size_of(&tag), tag }
    }
}

impl Style {
    fn write(self, fields: &mut Fields) {
        let mut put = |name, tag: Option<Tag>| fields.extend(tag.map(|it| (name, it)));
        put("color", self.color.map(Tag::String));
        put("shadow_color", self.shadow_color.map(Tag::Int));
        for (name, flag) in FLAGS.into_iter().zip(self.flags) {
            put(name, flag.map(|it| Tag::Byte(it.into())));
        }
        put("click_event", self.click_event.map(|it| it.tag.clone()));
        put("hover_event", self.hover_event.map(|it| it.tag.clone()));
        put("insertion", self.insertion.map(Tag::String));
        put("font", self.font.map(Tag::String));
    }

    /// `setParent` and `mergeParent`
    fn inherit(&mut self, parent: &Self) {
        fn or<T: Clone>(own: &mut Option<T>, parent: &Option<T>) {
            if own.is_none() {
                own.clone_from(parent);
            }
        }
        or(&mut self.color, &parent.color);
        or(&mut self.shadow_color, &parent.shadow_color);
        self.flags.iter_mut().zip(&parent.flags).for_each(|(own, parent)| or(own, parent));
        or(&mut self.click_event, &parent.click_event);
        or(&mut self.hover_event, &parent.hover_event);
        or(&mut self.insertion, &parent.insertion);
        or(&mut self.font, &parent.font);
    }
}

impl Component {
    fn new(content: Content) -> Self {
        Self { content, siblings: Vec::new(), style: Style::default() }
    }

    fn write(self) -> Tag {
        let mut fields = Fields::new();
        let separator = |it: Option<Box<Component>>| it.map(|it| ("separator", it.write()));
        // A text that has nothing else is only a string
        let mut only = None;
        match self.content {
            Content::Text(text) => only = Some(Tag::String(text)),
            Content::Translation { key, fallback, with } => {
                fields.push(("translate", Tag::String(key)));
                fields.extend(fallback.map(|it| ("fallback", Tag::String(it))));
                if !with.is_empty() {
                    let argument = |it| match it {
                        Argument::Value(tag) => tag,
                        Argument::Text(text) => text.write(),
                    };
                    fields.push(("with", list_of(with.into_iter().map(argument).collect())));
                }
            }
            Content::Keybind(key) => fields.push(("keybind", Tag::String(key))),
            Content::Score { name, objective } => {
                fields.push(("score", merged(vec![("name", Tag::String(name)), ("objective", Tag::String(objective))])));
            }
            Content::Selector { selector, separator: between } => {
                fields.push(("selector", Tag::String(selector)));
                fields.extend(separator(between));
            }
            Content::Nbt { path, interpret, separator: between, source: (name, of) } => {
                fields.push(("nbt", Tag::String(path)));
                if interpret {
                    fields.push(("interpret", Tag::Byte(1)));
                }
                fields.extend(separator(between));
                fields.push((name, Tag::String(of)));
            }
        }
        if !self.siblings.is_empty() {
            fields.push(("extra", list_of(self.siblings.into_iter().map(Self::write).collect())));
        }
        self.style.write(&mut fields);
        match only {
            Some(text) if fields.is_empty() => text,
            Some(text) => {
                fields.insert(0, ("text", text));
                merged(fields)
            }
            None => merged(fields),
        }
    }

    /// Takes a text apart into its parts, one after the other, each with its whole style
    fn flatten(self, parts: &mut Vec<Component>) {
        let Self { content, siblings, style } = self;
        let mut siblings = siblings;
        siblings.iter_mut().for_each(|it| it.style.inherit(&style));
        // Java loses the fallback when it copies one, and also in its arguments and separators
        parts.push(Self { content: content.copy(), siblings: Vec::new(), style });
        siblings.into_iter().for_each(|it| it.flatten(parts));
    }

    /// `copy`
    fn copy(self) -> Self {
        Self { content: self.content.copy(), siblings: self.siblings.into_iter().map(Self::copy).collect(), style: self.style }
    }
}

impl Content {
    /// `shallowCopy`
    fn copy(self) -> Self {
        match self {
            Self::Translation { key, with, .. } => {
                let argument = |it| match it {
                    Argument::Text(text) => Argument::Text(text.copy()),
                    value => value,
                };
                Self::Translation { key, fallback: None, with: with.into_iter().map(argument).collect() }
            }
            Self::Selector { selector, separator } => Self::Selector { selector, separator: separator.map(|it| Box::new(it.copy())) },
            other => other,
        }
    }
}

// What dialogs need

fn is_break(unit: u16) -> bool {
    unit == u16::from(b'\n')
}

/// `split` at each new line. There is always at least one part.
pub(super) fn split(tag: &Tag) -> Result<Vec<Tag>, Error> {
    /// `addCurrent`: a line of all its parts
    fn end(line: &mut Vec<Component>, lines: &mut Vec<Tag>, left: &mut usize) -> Result<(), Error> {
        let events = line.iter().flat_map(|it| [&it.style.click_event, &it.style.hover_event]).flatten();
        let size = events.map(|it| it.size).sum();
        *left = left.checked_sub(size).ok_or(ErrorKind::Limit("the events of a text"))?;
        let was_empty = line.is_empty();
        line.retain(|it| !matches!(&it.content, Content::Text(text) if text.is_empty()));
        if line.len() == 1 {
            lines.extend(line.pop().map(Component::write));
        } else if !was_empty {
            let siblings = std::mem::take(line);
            lines.push(Component { siblings, ..Component::new(Content::Text("".into())) }.write());
        }
        Ok(())
    }

    let mut parts = Vec::new();
    read(tag)?.flatten(&mut parts);
    let (mut lines, mut line, mut left) = (Vec::new(), Vec::new(), MAX_EVENTS);
    for part in parts {
        let Content::Text(text) = &part.content else {
            line.push(part);
            continue;
        };
        let units: Vec<u16> = text.units().collect();
        for (index, piece) in units.split(|it| is_break(*it)).enumerate() {
            if index > 0 {
                end(&mut line, &mut lines, &mut left)?;
            }
            let content = Content::Text(Text::from_utf16(piece.iter().copied()));
            line.push(Component { content, siblings: Vec::new(), style: part.style.clone() });
        }
    }
    end(&mut line, &mut lines, &mut left)?;
    Ok(lines)
}

/// White and upright, unless the text has a colour itself. Names and descriptions of items look different otherwise.
pub(super) fn fix_style(tag: &Tag) -> Result<Tag, Error> {
    let mut text = read(tag)?;
    text.style.color.get_or_insert_with(|| "white".into());
    text.style.flags[ITALIC] = Some(false);
    Ok(text.write())
}

/// `translate(String, Tag...)`
pub(super) fn translate_with(key: impl Into<Text>, with: &[&Tag]) -> Result<Tag, Error> {
    let with = with.iter().map(|it| read(it).map(Argument::Text)).collect::<Result<_, _>>()?;
    Ok(Component::new(Content::Translation { key: key.into(), fallback: None, with }).write())
}

/// `translate(String, Object...)` with a number
pub(super) fn translate_number(key: &str, number: i32) -> Tag {
    let with = vec![Argument::Value(Tag::Int(number))];
    Component::new(Content::Translation { key: key.into(), fallback: None, with }).write()
}

/// `translate(String)`
pub(super) fn translate(key: impl Into<Text>) -> Tag {
    let entries = [("translate", Tag::String(key.into())), ("color", Tag::String("white".into())), ("italic", Tag::Byte(0))];
    Tag::Compound(entries.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Tag {
        Tag::String(text.into())
    }

    #[test]
    fn lines_keep_the_style_of_what_they_were_in() {
        let inner = Tag::Compound([("text", text("b\n\nc")), ("bold", Tag::Byte(1))].into_iter().collect());
        let extra = Tag::List(List::from_tags(vec![inner]));
        let whole = Tag::Compound([("text", text("a")), ("color", text("RED")), ("extra", extra)].into_iter().collect());
        let lines = split(&whole).unwrap();
        assert_eq!(lines.len(), 3);
        let first = lines[0].as_compound().unwrap();
        assert_eq!(first.get("extra").unwrap().as_list().unwrap().tags().len(), 2);
        assert_eq!(lines[1], text(""));
        let last = Tag::Compound([("text", text("c")), ("color", text("red")), ("bold", Tag::Byte(1))].into_iter().collect());
        assert_eq!(lines[2], last);
    }

    #[test]
    fn many_lines_with_the_same_event_have_a_limit() {
        let value = [("action", text("show_text")), ("value", text(&"a".repeat(1 << 16)))].into_iter().collect();
        let lines = |count| {
            let all = [("text", text(&"a\n".repeat(count))), ("hover_event", Tag::Compound(Compound::clone(&value)))];
            split(&Tag::Compound(all.into_iter().collect()))
        };
        assert_eq!(lines(20).unwrap().len(), 21);
        assert!(matches!(lines(200).unwrap_err().kind(), ErrorKind::Limit(_)));
    }

    #[test]
    fn a_nested_text_takes_neither_the_stack_nor_forever() {
        // Both `selector` and `nbt` look at the separator, and what is in the middle is wrong
        let mut tag = Tag::Byte(1);
        for _ in 0..90 {
            tag = Tag::Compound([("selector", text("")), ("nbt", text("")), ("separator", tag)].into_iter().collect());
        }
        assert!(matches!(fix_style(&tag).unwrap_err().kind(), ErrorKind::Limit(_)));
        let nested = |depth| {
            (0..depth).fold(text("a"), |tag, _| {
                Tag::Compound([("text", text("b")), ("extra", Tag::List(List::from_tags(vec![tag])))].into_iter().collect())
            })
        };
        assert_eq!(split(&nested(90)).unwrap().len(), 1);
        assert!(matches!(split(&nested(500)).unwrap_err().kind(), ErrorKind::Limit(_)));
    }
}
