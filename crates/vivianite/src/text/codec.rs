//! Texts since 1.20.3, as JSON and as NBT
// Ported from MCStructs: text.serializer.TextComponentCodec, text.serializer.v1_20_3.*, text.serializer.v1_20_5.*,
// text.serializer.v1_21_2.*, text.serializer.v1_21_4.*, text.serializer.v1_21_5.*, text.serializer.v1_21_6.*

use super::SerializerVersion::{self, V1_20_5, V1_21_4, V1_21_6};
use super::component::*;
use super::data::{Data, Mode};
use super::snbt::Dialect;
use super::{Fault, MAX_DEPTH, Part, compound, uri};
use crate::java;
use crate::json::Json;
use crate::nbt::{Compound, Tag, Text};
use std::cell::Cell;
use std::sync::Arc;

/// How many bytes of texts in texts are read for one text, as each could have others in it several times. A text with parts counts as
/// [COST], as Java tries kinds of text one after the other: a separator can be read twice, and so can one in it.
pub(super) const MAX_NESTED: usize = 1 << 22;
pub(super) const COST: usize = 16;

pub(super) fn read<D: Data>(data: &D, version: SerializerVersion) -> Part<Component> {
    let left = Cell::new(MAX_NESTED);
    Reader { mode: Mode { version, is_lenient: version < V1_20_5 }, depth: 0, left: &left, fork: None }.text(data)
}

/// What Java throws while it tries something, and then goes on as if it was refused
fn caught<T>(part: Part<T>) -> Part<T> {
    part.map_err(|fault| if fault == Fault::Limit { fault } else { Fault::Refused })
}

#[derive(Clone, Copy)]
struct Reader<'a> {
    mode: Mode,
    depth: usize,
    /// Of [MAX_NESTED]
    left: &'a Cell<usize>,
    /// Java makes a converter of its own for a text in an entity, and counts the parts of translations with it
    fork: Option<&'a Counter>,
}

impl Reader<'_> {
    fn optional<D: Data, T>(&self, map: &D, name: &str, read: impl FnOnce(&D) -> Part<T>) -> Part<Option<T>> {
        map.get(name).map(read).transpose()
    }

    fn required<D: Data, T>(&self, map: &D, name: &str, read: impl FnOnce(&D) -> Part<T>) -> Part<T> {
        read(map.get(name).ok_or(Fault::Refused)?)
    }

    fn text_of<D: Data>(&self, map: &D, name: &str) -> Part<Text> {
        self.required(map, name, |it| it.as_text().cloned())
    }

    fn text<D: Data>(&self, data: &D) -> Part<Component> {
        if self.depth >= MAX_DEPTH {
            return Err(Fault::Limit);
        }
        let inner = Self { depth: self.depth + 1, ..*self };
        if let Ok(text) = data.as_text() {
            Ok(text.clone().into())
        } else if data.is_map() {
            self.take(COST)?;
            inner.styled(data)
        } else {
            let mut texts = inner.texts(data)?.into_iter();
            let mut first = texts.next().ok_or(Fault::Refused)?;
            first.siblings.extend(texts);
            Ok(first)
        }
    }

    /// At least one
    fn texts<D: Data>(&self, data: &D) -> Part<Vec<Component>> {
        let texts = data.as_list()?.iter().map(|it| self.text(&**it)).collect::<Part<Vec<_>>>()?;
        if texts.is_empty() { Err(Fault::Refused) } else { Ok(texts) }
    }

    fn styled<D: Data>(&self, map: &D) -> Part<Component> {
        let content = self.content(map)?;
        let siblings = self.optional(map, "extra", |it| self.texts(it))?.unwrap_or_default();
        Ok(Component { content, siblings, style: self.style(map)? })
    }

    /// If it doesn't say which kind it is, the first one that fits
    fn content<D: Data>(&self, map: &D) -> Part<Content> {
        const KINDS: [&str; 6] = ["text", "translatable", "keybind", "score", "selector", "nbt"];
        if let Some(kind) = map.get("type") {
            let kind = kind.as_text()?;
            return KINDS.iter().find(|it| kind == *it).map_or(Err(Fault::Refused), |it| self.content_of(it, map));
        }
        self.first(&KINDS, |it| self.content_of(it, map))
    }

    fn first<T>(&self, kinds: &[&str], read: impl Fn(&str) -> Part<T>) -> Part<T> {
        for kind in kinds {
            match read(kind) {
                Err(Fault::Refused) => {}
                result => return result,
            }
        }
        Err(Fault::Refused)
    }

    fn content_of<D: Data>(&self, kind: &str, map: &D) -> Part<Content> {
        Ok(match kind {
            "text" => Content::Text(self.text_of(map, "text")?),
            "translatable" => Content::Translation(Box::new(Translation {
                key: self.text_of(map, "translate")?,
                fallback: map.get("fallback").and_then(|it| it.as_text().ok().cloned()),
                arguments: self.optional(map, "with", |it| self.arguments(it))?.unwrap_or_default(),
            })),
            "keybind" => Content::Keybind(self.text_of(map, "keybind")?),
            "score" => self.required(map, "score", |it| {
                let (name, objective) = (self.text_of(it, "name")?, self.text_of(it, "objective")?);
                Ok(Content::Score(Box::new(Score { name, objective, value: None })))
            })?,
            "selector" => Content::Selector(Box::new(Selector {
                selector: self.text_of(map, "selector")?,
                separator: self.optional(map, "separator", |it| self.text(it))?,
            })),
            _ => Content::Nbt(Box::new(Nbt {
                path: self.text_of(map, "nbt")?,
                interpret: self.lenient(map, "interpret", |it| it.as_bool(self.mode))?.unwrap_or_default(),
                separator: self.lenient(map, "separator", |it| self.text(it))?,
                source: self.source(map)?,
            })),
        })
    }

    /// As if it wasn't there if it is refused
    fn lenient<D: Data, T>(&self, map: &D, name: &str, read: impl FnOnce(&D) -> Part<T>) -> Part<Option<T>> {
        match self.optional(map, name, read) {
            Err(Fault::Refused) => Ok(None),
            result => result,
        }
    }

    fn source<D: Data>(&self, map: &D) -> Part<Source> {
        const KINDS: [&str; 3] = ["entity", "block", "storage"];
        let read = |kind: &str| {
            let text = self.text_of(map, kind)?;
            Ok(match kind {
                "entity" => Source::Entity(text),
                "block" => Source::Block(text),
                _ => Source::Storage(caught(Identifier::of_text(&text))?),
            })
        };
        if let Some(kind) = map.get("source") {
            let kind = kind.as_text()?;
            return KINDS.iter().find(|it| kind == *it).map_or(Err(Fault::Refused), |it| read(it));
        }
        self.first(&KINDS, read)
    }

    fn arguments<D: Data>(&self, data: &D) -> Part<Vec<Argument>> {
        let argument = |it: &D| match it.as_argument() {
            Err(Fault::Refused) => self.text(it).map(|text| match text.as_plain() {
                Some(plain) if self.mode.version < V1_21_6 => Argument::Text(plain.clone()),
                _ => Argument::Component(text),
            }),
            result => result,
        };
        data.as_list()?.iter().map(|it| argument(it)).collect()
    }

    fn style<D: Data>(&self, map: &D) -> Part<Style> {
        let is_new = self.mode.version >= V1_21_6;
        let identifier = |it: &D| caught(Identifier::of_text(it.as_text()?));
        let bool = |name| self.optional(map, name, |it| it.as_bool(self.mode));
        let color = self.optional(map, "color", |it| Formatting::parse(it.as_text()?).ok_or(Fault::Refused))?;
        let has_shadow = self.mode.version >= V1_21_4;
        let mut style = Style {
            color: None,
            shadow_color: if has_shadow { self.optional(map, "shadow_color", |it| self.argb(it))? } else { None },
            obfuscated: bool("obfuscated")?,
            bold: bool("bold")?,
            strikethrough: bool("strikethrough")?,
            underlined: bool("underlined")?,
            italic: bool("italic")?,
            click: self.optional(map, if is_new { "click_event" } else { "clickEvent" }, |it| self.click(it).map(Arc::new))?,
            hover: self.optional(map, if is_new { "hover_event" } else { "hoverEvent" }, |it| self.hover(it).map(Arc::new))?,
            insertion: self.optional(map, "insertion", |it| it.as_text().cloned())?.map(Arc::new),
            font: self.optional(map, "font", identifier)?,
        };
        style.color = match color {
            None => None,
            Some(Formatting::Color(color)) => Some(color),
            // The constructor of the style throws
            Some(_) => return Err(Fault::Thrown),
        };
        Ok(style)
    }

    fn argb<D: Data>(&self, data: &D) -> Part<i32> {
        match data.as_int(self.mode) {
            Err(Fault::Refused) => {}
            result => return result,
        }
        let all = data.as_list()?;
        let [red, green, blue, alpha] = all.as_slice() else { return Err(Fault::Refused) };
        let part = |it: &D| Ok((it.as_float(self.mode)? * 255.0) as i32);
        let (red, green, blue, alpha) = (part(red)?, part(green)?, part(blue)?, part(alpha)?);
        Ok(alpha << 24 | red << 16 | green << 8 | blue)
    }

    fn click<D: Data>(&self, map: &D) -> Part<Click> {
        let action = self.required(map, "action", |it| ClickAction::by_name(it.as_text()?).ok_or(Fault::Refused))?;
        if !action.is_user_definable() {
            return Err(Fault::Refused);
        }
        let value = if self.mode.version < V1_21_6 {
            self.text_of(map, "value")?
        } else if action == ClickAction::ChangePage {
            page(self.required(map, "page", |it| it.as_int(self.mode))?)?.to_string().into()
        } else {
            let value = self.text_of(map, value_name(action))?;
            let is_right = match action {
                ClickAction::OpenUrl => uri::is_web(&value),
                ClickAction::CopyToClipboard => true,
                _ => is_chat(&value),
            };
            if !is_right {
                return Err(Fault::Refused);
            }
            value
        };
        Ok(Click::new(action, value))
    }

    fn hover<D: Data>(&self, map: &D) -> Part<Hover> {
        let action = self.text_of(map, "action")?;
        if self.mode.version >= V1_21_6 {
            return match &*action.to_utf8() {
                "show_text" => Ok(Hover::Text(Some(self.required(map, "value", |it| self.text(it))?))),
                "show_item" => Ok(Hover::Item(self.item(map)?)),
                "show_entity" => Ok(Hover::Entity(self.entity(map, "id", "uuid")?)),
                _ => Err(Fault::Refused),
            };
        }
        let new = self.required(map, "contents", |it| match &*action.to_utf8() {
            "show_text" => Ok(Hover::Text(Some(self.text(it)?))),
            "show_item" => Ok(Hover::Item(self.item_or_id(it)?)),
            "show_entity" => Ok(Hover::Entity(self.entity(it, "type", "id")?)),
            _ => Err(Fault::Refused),
        });
        if new != Err(Fault::Refused) {
            return new;
        }
        if !["show_text", "show_item", "show_entity"].iter().any(|it| action == *it) {
            return Err(Fault::Refused);
        }
        let value = self.required(map, "value", |it| self.text(it))?;
        match &*action.to_utf8() {
            "show_text" => Ok(Hover::Text(Some(value))),
            "show_item" => caught(self.old_item(&value)).map(Hover::Item),
            _ => caught(self.old_entity(&value)).map(Hover::Entity),
        }
    }

    fn item_or_id<D: Data>(&self, data: &D) -> Part<Item> {
        let id = |data: &D| {
            let id = caught(Identifier::of_text(data.as_text()?))?;
            // Nothing is no item since 1.20.5
            if self.mode.version >= V1_20_5 && id.as_str() == AIR { Err(Fault::Refused) } else { Ok(id) }
        };
        if data.is_map() { self.item(data) } else { Ok(Item { id: id(data)?, count: 1, tag: None }) }
    }

    fn item<D: Data>(&self, map: &D) -> Part<Item> {
        let id = self.required(map, "id", |it| caught(Identifier::of_text(it.as_text()?)))?;
        if (V1_20_5..V1_21_6).contains(&self.mode.version) && id.as_str() == AIR {
            return Err(Fault::Refused);
        }
        let count = self.optional(map, "count", |it| count(it.as_int(self.mode)?, self.mode.version))?.unwrap_or(1);
        let tag = if self.mode.version < V1_20_5 {
            self.optional(map, "tag", |it| caught(self.snbt(it.as_text()?)))?
        } else {
            let is_copied = self.fork.is_some_and(|it| it.get().is_some());
            self.optional(map, "components", |it| caught(it.to_compound(self.mode, is_copied)))?
        };
        Ok(Item { id, count, tag })
    }

    fn entity<D: Data>(&self, map: &D, kind: &str, id: &str) -> Part<Entity> {
        let kind = self.required(map, kind, |it| caught(Identifier::of_text(it.as_text()?)))?;
        let id = self.required(map, id, |it| match it.as_int_array() {
            Ok(ints) if let [a, b, c, d] = *ints.as_slice() => {
                Ok([a, b, c, d].into_iter().fold(0, |uuid, part| uuid << 32 | u128::from(part as u32)))
            }
            Ok(_) | Err(Fault::Refused) => parse_uuid(it.as_text()?).ok_or(Fault::Refused),
            Err(fault) => Err(fault),
        })?;
        let name = self.optional(map, "name", |it| self.text(it))?;
        Ok(Entity { kind, id, name })
    }

    fn snbt(&self, text: &Text) -> Part<Compound> {
        self.take(text.as_bytes().len())?;
        compound(Dialect::V1_14.read(text)?)
    }

    fn take(&self, size: usize) -> Part<()> {
        self.left.set(self.left.get().checked_sub(size).ok_or(Fault::Limit)?);
        Ok(())
    }

    fn old_item(&self, value: &Component) -> Part<Item> {
        let map = self.snbt(&value.plain_text(None)?)?;
        if self.mode.version >= V1_20_5 {
            return self.item(&Tag::Compound(map));
        }
        let count = if let Some(Tag::Byte(it)) = map.get("Count") { i32::from(*it) } else { 0 };
        let tag = map.get("tag").and_then(Tag::as_compound).cloned();
        Ok(Item { id: Identifier::of_text(&text_or_empty(&map, "id"))?, count, tag })
    }

    fn old_entity(&self, value: &Component) -> Part<Entity> {
        let own = Counter::default();
        let counter = self.fork.unwrap_or(&own);
        let map = self.snbt(&value.plain_text(Some(counter))?)?;
        // The converter for the name goes on with the count, if there is one
        let count = Cell::new(counter.get());
        let fork = count.get().map(|_| &count);
        let mode = Mode { is_lenient: fork.is_some() || self.mode.version < V1_20_5, ..self.mode };
        let name = text_or_empty(&map, "name");
        self.take(name.as_bytes().len())?;
        let name = Json::parse_text(&name).map_err(|_| Fault::Refused)?;
        let name = Reader { mode, depth: self.depth, left: self.left, fork }.text(&name)?;
        Ok(Entity {
            kind: Identifier::of_text(&text_or_empty(&map, "type"))?,
            id: parse_uuid(&text_or_empty(&map, "id")).ok_or(Fault::Thrown)?,
            name: Some(name),
        })
    }
}

const AIR: &str = "minecraft:air";

pub(super) fn text_or_empty(map: &Compound, name: &str) -> Text {
    map.get(name).and_then(Tag::as_text).cloned().unwrap_or_default()
}

pub(super) fn parse_uuid(text: &Text) -> Option<u128> {
    java::parse_uuid(text.as_str()?).ok()
}

/// How the value of an event is called since 1.21.5
fn value_name(action: ClickAction) -> &'static str {
    match action {
        ClickAction::OpenUrl => "url",
        ClickAction::RunCommand | ClickAction::SuggestCommand => "command",
        ClickAction::ChangePage => "page",
        _ => "value",
    }
}

/// What can be typed in
fn is_chat(text: &Text) -> bool {
    text.units().all(|it| it >= 32 && it != 127 && it != 0xA7)
}

fn page(number: i32) -> Part<i32> {
    if number >= 1 { Ok(number) } else { Err(Fault::Refused) }
}

/// Checked for reading and writing
fn count(count: i32, version: SerializerVersion) -> Part<i32> {
    let max = if version >= V1_21_6 { 99 } else { i32::MAX };
    if version < V1_20_5 || (1..=max).contains(&count) { Ok(count) } else { Err(Fault::Refused) }
}

pub(super) fn write<D: Data>(component: &Component, version: SerializerVersion) -> Part<D> {
    if let Some(text) = component.as_plain() {
        return Ok(D::of_text(text.clone()));
    }
    let mut map = Vec::new();
    write_content(&component.content, version, &mut map)?;
    if !component.siblings.is_empty() {
        let extra = component.siblings.iter().map(|it| write(it, version)).collect::<Part<_>>()?;
        map.push(("extra".into(), D::of_list(extra, version)));
    }
    write_style(&component.style, version, &mut map)?;
    Ok(D::of_map(map))
}

type Entries<D> = Vec<(Text, D)>;

fn write_content<D: Data>(content: &Content, version: SerializerVersion, map: &mut Entries<D>) -> Part<()> {
    let mut put = |name: &str, value: D| map.push((name.into(), value));
    match content {
        Content::Text(it) => put("text", D::of_text(it.clone())),
        Content::Keybind(it) => put("keybind", D::of_text(it.clone())),
        Content::Translation(it) => {
            put("translate", D::of_text(it.key.clone()));
            if let Some(fallback) = &it.fallback {
                put("fallback", D::of_text(fallback.clone()));
            }
            if !it.arguments.is_empty() {
                let arguments = it.arguments.iter().map(|it| write_argument(it, version)).collect::<Part<_>>()?;
                put("with", D::of_list(arguments, version));
            }
        }
        Content::Score(it) => {
            let parts = [("name", &it.name), ("objective", &it.objective)];
            put("score", D::of_map(parts.map(|(name, text)| (name.into(), D::of_text(text.clone()))).into()));
        }
        Content::Selector(it) => {
            put("selector", D::of_text(it.selector.clone()));
            if let Some(separator) = &it.separator {
                put("separator", write(separator, version)?);
            }
        }
        Content::Nbt(it) => {
            put("nbt", D::of_text(it.path.clone()));
            if it.interpret {
                put("interpret", D::of_bool(true));
            }
            if let Some(separator) = &it.separator {
                put("separator", write(separator, version)?);
            }
            match &it.source {
                Source::Entity(it) => put("entity", D::of_text(it.clone())),
                Source::Block(it) => put("block", D::of_text(it.clone())),
                Source::Storage(it) => put("storage", D::of_text(it.as_str().into())),
            }
        }
    }
    Ok(())
}

fn write_argument<D: Data>(argument: &Argument, version: SerializerVersion) -> Part<D> {
    Ok(match argument {
        Argument::Null => return Err(Fault::Thrown),
        Argument::Bool(it) => D::of_bool(*it),
        Argument::Number(it) => D::of_number(it)?,
        Argument::Text(it) => D::of_text(it.clone()),
        Argument::Component(it) => write(it, version)?,
    })
}

fn write_style<D: Data>(style: &Style, version: SerializerVersion, map: &mut Entries<D>) -> Part<()> {
    let is_new = version >= V1_21_6;
    let mut put = |name: &str, value: Option<D>| map.extend(value.map(|it| (name.into(), it)));
    put("color", style.color.map(|it| D::of_text((&*it.text()).into())));
    if version >= V1_21_4 {
        put("shadow_color", style.shadow_color.map(D::of_int));
    }
    put("obfuscated", style.obfuscated.map(D::of_bool));
    put("bold", style.bold.map(D::of_bool));
    put("strikethrough", style.strikethrough.map(D::of_bool));
    put("underlined", style.underlined.map(D::of_bool));
    put("italic", style.italic.map(D::of_bool));
    let click = style.click.as_ref().map(|it| write_click(it, version)).transpose()?;
    put(if is_new { "click_event" } else { "clickEvent" }, click);
    let hover = style.hover.as_ref().map(|it| write_hover(it, version)).transpose()?;
    put(if is_new { "hover_event" } else { "hoverEvent" }, hover);
    put("insertion", style.insertion.as_deref().cloned().map(D::of_text));
    put("font", style.font.as_ref().map(|it| D::of_text(it.as_str().into())));
    Ok(())
}

fn write_click<D: Data>(click: &Click, version: SerializerVersion) -> Part<D> {
    let is_new = version >= V1_21_6;
    let value = match click.action {
        ClickAction::OpenUrl if is_new && !uri::is_valid(&click.value) => return Err(Fault::Thrown),
        ClickAction::RunCommand | ClickAction::SuggestCommand if is_new && !is_chat(&click.value) => return Err(Fault::Refused),
        ClickAction::ChangePage if is_new => {
            let number = click.value.as_str().and_then(|it| java::parse_int(Some(it)).ok());
            D::of_int(page(number.ok_or(Fault::Thrown)?)?)
        }
        action if !action.is_user_definable() => return Err(Fault::Refused),
        _ => D::of_text(click.value.clone()),
    };
    let name = if is_new { value_name(click.action) } else { "value" };
    Ok(D::of_map(vec![(name.into(), value), ("action".into(), D::of_text(click.action.name().into()))]))
}

fn write_hover<D: Data>(hover: &Hover, version: SerializerVersion) -> Part<D> {
    let is_new = version >= V1_21_6;
    let (action, mut map) = match hover {
        Hover::Text(None) => ("show_text", Vec::new()),
        Hover::Text(Some(it)) if is_new => ("show_text", vec![("value".into(), write(it, version)?)]),
        Hover::Text(Some(it)) => ("show_text", vec![("contents".into(), write(it, version)?)]),
        Hover::Item(it) if is_new => ("show_item", write_item(it, version)?),
        Hover::Item(it) => ("show_item", vec![("contents".into(), write_item_or_id(it, version)?)]),
        Hover::Entity(it) if is_new => ("show_entity", write_entity(it, "id", "uuid", version)?),
        Hover::Entity(it) => ("show_entity", vec![("contents".into(), D::of_map(write_entity(it, "type", "id", version)?))]),
        Hover::Achievement(_) => return Err(Fault::Refused),
        Hover::LegacyItem(_) | Hover::LegacyEntity(_) => return Err(Fault::Thrown),
    };
    map.push(("action".into(), D::of_text(action.into())));
    Ok(D::of_map(map))
}

/// If there is something wrong with an item, only its id
fn write_item_or_id<D: Data>(item: &Item, version: SerializerVersion) -> Part<D> {
    let is_air = version >= V1_20_5 && item.id.as_str() == AIR;
    match write_item(item, version) {
        _ if is_air => Err(Fault::Refused),
        Err(Fault::Refused) if version >= V1_20_5 => Ok(D::of_text(item.id.as_str().into())),
        map => map.map(D::of_map),
    }
}

fn write_item<D: Data>(item: &Item, version: SerializerVersion) -> Part<Entries<D>> {
    let count = count(item.count, version)?;
    let mut map = vec![("id".into(), D::of_text(item.id.as_str().into()))];
    if version >= V1_20_5 || count != 1 {
        map.push(("count".into(), D::of_int(count)));
    }
    match &item.tag {
        None => {}
        Some(tag) if version >= V1_20_5 => map.push(("components".into(), caught(D::of_compound(tag))?)),
        Some(tag) => map.push(("tag".into(), D::of_text(caught(Dialect::V1_14.write(&Tag::Compound(tag.clone())))?))),
    }
    Ok(map)
}

fn write_entity<D: Data>(entity: &Entity, kind: &str, id: &str, version: SerializerVersion) -> Part<Entries<D>> {
    let mut map = vec![(kind.into(), D::of_text(entity.kind.as_str().into())), (id.into(), D::of_uuid(entity.id))];
    if let Some(name) = &entity.name {
        map.push(("name".into(), write(name, version)?));
    }
    Ok(map)
}
