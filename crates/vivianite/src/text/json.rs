//! Texts before 1.20.3, which were JSON only
// Ported from MCStructs: text.serializer.TextComponentSerializer, text.serializer.legacy.*, text.serializer.v1_6.*,
// text.serializer.v1_7.*, text.serializer.v1_8.*, text.serializer.v1_9.*, text.serializer.v1_12.*, text.serializer.v1_14.*,
// text.serializer.v1_15.*, text.serializer.v1_16.*, text.serializer.v1_17.*, text.serializer.v1_18.*, text.serializer.v1_19_4.*,
// text.utils.JsonUtils, text.utils.LegacyGson

use super::SerializerVersion::{self, *};
use super::codec::{COST, MAX_NESTED, parse_uuid, text_or_empty};
use super::component::*;
use super::snbt::Dialect;
use super::{Fault, MAX_DEPTH, Part, compound, read_leniently};
use crate::java;
use crate::json::{Json, Object};
use crate::nbt::{Compound, Tag, Text};
use std::cell::{Cell, RefCell};
use std::sync::Arc;

/// `toComponent` of a string. Nothing is a text too.
pub(super) fn read_text(text: &Text, version: SerializerVersion) -> Part<Option<Component>> {
    let json = match version {
        _ if version < V1_9 => return read_text_leniently(text, version),
        V1_9 if !starts_right(text) => return Err(Fault::Syntax),
        V1_9 => Json::parse_strictly(&fix_escapes(text)),
        _ => Json::parse_strictly(text),
    };
    read(&json.map_err(|_| Fault::Syntax)?, version)
}

/// `deserialize` of a string
pub(super) fn read_text_leniently(text: &Text, version: SerializerVersion) -> Part<Option<Component>> {
    if version <= V1_9 { read_leniently(&fix_escapes(text), |it| read(it, version)) } else { read_leniently(text, |it| read(it, version)) }
}

/// `toComponent` of JSON
pub(super) fn read(json: &Json, version: SerializerVersion) -> Part<Option<Component>> {
    let (left, forks) = (Cell::new(MAX_NESTED), RefCell::new(vec![Fork::default()]));
    Reader { version, depth: 0, left: &left, forks: &forks, fork: 0 }.any(json)
}

/// Old versions of Gson only took the `\` away in front of a letter that they didn't know
fn fix_escapes(text: &Text) -> Text {
    let mut fixed = Vec::with_capacity(text.as_bytes().len());
    let (mut quote, mut is_escaped) = (None, false);
    for byte in text.as_bytes() {
        if is_escaped {
            if !b"utbnrf\n'\"\\/".contains(byte) {
                fixed.pop();
            }
            is_escaped = false;
        } else if quote.is_none() && matches!(byte, b'"' | b'\'') {
            quote = Some(*byte);
        } else if quote == Some(*byte) {
            quote = None;
        } else if quote.is_some() && *byte == b'\\' {
            is_escaped = true;
        }
        fixed.push(*byte);
    }
    Text::from_bytes(fixed)
}

/// `checkStartingType`
fn starts_right(text: &Text) -> bool {
    let first = text.as_bytes().iter().find(|it| !b"\n \r\t".contains(it));
    first.is_none_or(|it| b"];,[{".contains(it))
}

/// The serializer that Java makes for the name of an entity, with its count of parts of translations. It has a deserializer for hover
/// events of its own, that begins with the serializer that everything has begun with, until it makes one itself.
#[derive(Default)]
struct Fork {
    next: usize,
    parts: Option<u32>,
}

#[derive(Clone, Copy)]
struct Reader<'a> {
    version: SerializerVersion,
    depth: usize,
    left: &'a Cell<usize>,
    forks: &'a RefCell<Vec<Fork>>,
    fork: usize,
}

/// `getAsString`
fn string(json: &Json) -> Part<Text> {
    match json {
        Json::Text(it) => Ok(it.clone()),
        Json::Bool(_) | Json::Number(_) => Ok((&*json.as_text().unwrap_or_default()).into()),
        Json::Array(all) => {
            if let [only] = all.as_slice() {
                string(only)
            } else {
                Err(Fault::Syntax)
            }
        }
        Json::Null | Json::Object(_) => Err(Fault::Thrown),
    }
}

/// `getAsBoolean`
fn boolean(json: &Json) -> Part<bool> {
    match json {
        Json::Bool(it) => Ok(*it),
        _ => Ok(string(json)?.as_str().is_some_and(|it| java::equals_ignore_case(it, Some("true")))),
    }
}

/// `JsonUtils.getString`
fn only_string(json: Option<&Json>) -> Part<Text> {
    match json {
        Some(json @ (Json::Text(_) | Json::Bool(_) | Json::Number(_))) => string(json),
        _ => Err(Fault::Syntax),
    }
}

/// `getAsJsonArray`
fn array(json: &Json) -> Part<&[Json]> {
    if let Json::Array(it) = json { Ok(it) } else { Err(Fault::Thrown) }
}

fn has_name(name: &Text, wanted: &str) -> bool {
    name.as_str().is_some_and(|it| java::equals_ignore_case(it, Some(wanted)))
}

impl Style {
    /// `setFormatting`
    pub(crate) fn set(&mut self, formatting: Option<Formatting>) {
        match formatting {
            None => {}
            Some(Formatting::Color(it)) => self.color = Some(it),
            Some(Formatting::Obfuscated) => self.obfuscated = Some(true),
            Some(Formatting::Bold) => self.bold = Some(true),
            Some(Formatting::Strikethrough) => self.strikethrough = Some(true),
            Some(Formatting::Underline) => self.underlined = Some(true),
            Some(Formatting::Italic) => self.italic = Some(true),
            Some(Formatting::Reset) => *self = Self { shadow_color: self.shadow_color, ..Self::default() },
        }
    }
}

impl Reader<'_> {
    /// `Gson.fromJson`
    fn any(&self, json: &Json) -> Part<Option<Component>> {
        if *json == Json::Null { Ok(None) } else { self.text(json) }
    }

    fn text(&self, json: &Json) -> Part<Option<Component>> {
        if self.depth >= MAX_DEPTH {
            return Err(Fault::Limit);
        }
        let inner = Self { depth: self.depth + 1, ..*self };
        match json {
            Json::Object(it) if self.version == V1_6 => inner.oldest(it),
            _ if self.version == V1_6 => Err(Fault::Syntax),
            Json::Object(it) => inner.object(it).map(Some),
            Json::Array(all) => {
                let mut first: Option<Component> = None;
                for json in all {
                    let text = inner.text(json)?;
                    match &mut first {
                        None => first = text,
                        Some(first) => first.siblings.push(text.ok_or(Fault::Thrown)?),
                    }
                }
                Ok(first)
            }
            Json::Null => Err(Fault::Json),
            primitive => Ok(Some(string(primitive)?.into())),
        }
    }

    fn oldest(&self, map: &Object) -> Part<Option<Component>> {
        let primitive = |name| map.get(name).and_then(|it| only_string(Some(it)).ok());
        let flag = |name| primitive(name).map(|it| has_name(&it, "true"));
        let mut style = Style::default();
        if let Some(color) = primitive("color") {
            style.set(Some(Formatting::by_name(&color).ok_or(Fault::Thrown)?));
        }
        for (own, name) in [
            (&mut style.bold, "bold"),
            (&mut style.italic, "italic"),
            (&mut style.underlined, "underlined"),
            (&mut style.obfuscated, "obfuscated"),
        ] {
            *own = flag(name).or(*own);
        }
        let mut component = None::<Component>;
        if let Some(text) = map.get("text") {
            let all = if let Json::Array(all) = text { all.as_slice() } else { std::slice::from_ref(text) };
            for part in all {
                let part = match part {
                    Json::Object(_) if !matches!(text, Json::Array(_)) => continue,
                    Json::Object(_) => self.text(part)?,
                    Json::Null | Json::Array(_) => continue,
                    primitive => Some(string(primitive)?.into()),
                };
                match &mut component {
                    None => component = part,
                    Some(first) => first.siblings.push(part.ok_or(Fault::Thrown)?),
                }
            }
        } else if let Some(key) = primitive("translate") {
            let arguments = match map.get("using") {
                None => Some(Vec::new()),
                Some(Json::Array(all)) => {
                    let argument = |it: &Json| match only_string(Some(it)) {
                        Ok(text) => Ok(Argument::Text(text)),
                        Err(_) => Ok(self.text(it)?.map_or(Argument::Null, Argument::Component)),
                    };
                    Some(all.iter().map(argument).collect::<Part<_>>()?)
                }
                Some(it) => only_string(Some(it)).ok().map(|it| vec![Argument::Text(it)]),
            };
            component = arguments.map(|it| Content::translation(key, it).into());
        }
        Ok(component.map(|it| Component { style, ..it }))
    }

    fn object(&self, map: &Object) -> Part<Component> {
        self.left.set(self.left.get().checked_sub(COST).ok_or(Fault::Limit)?);
        let content = self.content(map)?;
        let mut siblings = Vec::new();
        if let Some(extra) = map.get("extra") {
            for json in array(extra)? {
                siblings.push(self.text(json)?.ok_or(Fault::Thrown)?);
            }
            if siblings.is_empty() {
                return Err(Fault::Json);
            }
        }
        Ok(Component { content, siblings, style: self.style(map)? })
    }

    fn content(&self, map: &Object) -> Part<Content> {
        let version = self.version;
        // Older versions take a list with one text for this text
        let text = |json: &Json| if version >= V1_14 { only_string(Some(json)) } else { string(json) };
        if let Some(it) = map.get("text") {
            return Ok(Content::Text(text(it)?));
        }
        if let Some(it) = map.get("translate") {
            let key = text(it)?;
            let fallback = map.get("fallback").filter(|_| version >= V1_19_4).map(|it| only_string(Some(it))).transpose()?;
            let arguments = map.get("with").map_or(Ok(&[][..]), array)?.iter().map(|it| {
                Ok(match self.text(it)? {
                    None => Argument::Null,
                    Some(it) => it.as_plain().cloned().map_or(Argument::Component(it), Argument::Text),
                })
            });
            return Ok(Content::Translation(Box::new(Translation { key, arguments: arguments.collect::<Part<_>>()?, fallback })));
        }
        if version < V1_8 {
            return Err(Fault::Json);
        }
        if let Some(it) = map.get("score") {
            let Json::Object(it) = it else { return Err(Fault::Thrown) };
            if it.get("name").is_none() || it.get("objective").is_none() {
                return Err(Fault::Json);
            }
            let (name, objective) = (only_string(it.get("name"))?, only_string(it.get("objective"))?);
            let value = it.get("value").filter(|_| version < V1_16).map(|it| only_string(Some(it))).transpose()?;
            return Ok(Content::Score(Box::new(Score { name, objective, value })));
        }
        let separator = || {
            let separator = map.get("separator").filter(|_| version >= V1_17);
            separator.map_or(Ok(None), |it| self.text(it))
        };
        if let Some(it) = map.get("selector") {
            return Ok(Content::Selector(Box::new(Selector { selector: only_string(Some(it))?, separator: separator()? })));
        }
        if let Some(it) = map.get("keybind").filter(|_| version >= V1_12) {
            return Ok(Content::Keybind(only_string(Some(it))?));
        }
        let path = map.get("nbt").filter(|_| version >= V1_14).ok_or(Fault::Json)?;
        let path = only_string(Some(path))?;
        let interpret = match map.get("interpret") {
            None => false,
            Some(Json::Bool(it)) => *it,
            Some(_) => return Err(Fault::Syntax),
        };
        let separator = separator()?;
        let source = if let Some(it) = map.get("block") {
            Source::Block(only_string(Some(it))?)
        } else if let Some(it) = map.get("entity") {
            Source::Entity(only_string(Some(it))?)
        } else {
            let storage = map.get("storage").filter(|_| version >= V1_15).ok_or(Fault::Json)?;
            Source::Storage(Identifier::of_text(&only_string(Some(storage))?)?)
        };
        Ok(Content::Nbt(Box::new(Nbt { path, interpret, separator, source })))
    }

    fn style(&self, map: &Object) -> Part<Style> {
        let flag = |name| map.get(name).map(boolean).transpose();
        let mut style = Style {
            bold: flag("bold")?,
            italic: flag("italic")?,
            underlined: flag("underlined")?,
            strikethrough: flag("strikethrough")?,
            obfuscated: flag("obfuscated")?,
            ..Style::default()
        };
        let is_new = self.version >= V1_16;
        if let Some(it) = map.get("color") {
            style.set(if is_new { Formatting::parse(&only_string(Some(it))?) } else { Formatting::by_name(&string(it)?) });
        }
        if let Some(it) = map.get("insertion").filter(|_| self.version >= V1_8) {
            style.insertion = Some(Arc::new(if is_new { only_string(Some(it))? } else { string(it)? }));
        }
        if let Some(it) = map.get("clickEvent") {
            style.click = self.click(it)?.map(Arc::new);
        }
        if let Some(it) = map.get("hoverEvent") {
            style.hover = if is_new { self.hover(it)? } else { self.old_hover(it)? }.map(Arc::new);
        }
        if let Some(it) = map.get("font").filter(|_| is_new) {
            style.font = Some(Identifier::of_text(&only_string(Some(it))?).map_err(|_| Fault::Syntax)?);
        }
        Ok(style)
    }

    fn click(&self, json: &Json) -> Part<Option<Click>> {
        let is_new = self.version >= V1_16;
        let Json::Object(event) = json else { return Err(if is_new { Fault::Syntax } else { Fault::Thrown }) };
        let part = |name| match event.get(name) {
            it if is_new => only_string(it).map(Some),
            None => Ok(None),
            it => only_string(it).map(Some).map_err(|_| Fault::Thrown),
        };
        let (Some(action), Some(value)) = (part("action")?, part("value")?) else { return Ok(None) };
        if is_new && (has_name(&action, "show_dialog") || has_name(&action, "custom")) {
            return Err(Fault::Thrown);
        }
        let action = ClickAction::ALL.iter().find(|it| has_name(&action, it.0)).map(|it| it.1);
        let action = action.filter(|it| it.is_user_definable() && (is_new || *it != ClickAction::CopyToClipboard));
        Ok(action.map(|it| Click::new(it, value)))
    }

    /// The value has all of it
    fn old_hover(&self, json: &Json) -> Part<Option<Hover>> {
        let Json::Object(event) = json else { return Err(Fault::Thrown) };
        let action = event.get("action").map(|it| only_string(Some(it)).map_err(|_| Fault::Thrown)).transpose()?;
        let value = event.get("value").map_or(Ok(None), |it| self.any(it))?;
        let (Some(action), Some(value)) = (action, value) else { return Ok(None) };
        Ok(match () {
            () if has_name(&action, "show_text") => Some(Hover::Text(Some(value))),
            () if has_name(&action, "show_item") => Some(Hover::LegacyItem(value.plain_text(None)?)),
            () if has_name(&action, "show_entity") && self.version >= V1_8 => Some(Hover::LegacyEntity(value)),
            () if has_name(&action, "show_achievement") && self.version < V1_12 => Some(Hover::Achievement(value.plain_text(None)?)),
            () => None,
        })
    }

    fn hover(&self, json: &Json) -> Part<Option<Hover>> {
        let Json::Object(event) = json else { return Err(Fault::Syntax) };
        let Some(action) = event.get("action") else { return Ok(None) };
        let action = only_string(Some(action))?;
        let is = |name| has_name(&action, name);
        if !["show_text", "show_item", "show_entity", "show_achievement"].into_iter().any(is) {
            return Ok(None);
        }
        // The serializer that this one has right now
        let next = Self { fork: self.forks.borrow().get(self.fork).map_or(0, |it| it.next), ..*self };
        if let Some(contents) = event.get("contents") {
            return Ok(match contents {
                it if is("show_text") => Some(Hover::Text(next.any(it)?)),
                it if is("show_item") => Some(Hover::Item(item(it)?)),
                Json::Object(it) if is("show_entity") => Some(Hover::Entity(Entity {
                    kind: Identifier::of_text(&only_string(it.get("type"))?)?,
                    id: parse_uuid(&only_string(it.get("id"))?).ok_or(Fault::Thrown)?,
                    name: it.get("name").map_or(Ok(None), |it| next.any(it))?,
                })),
                _ => None,
            });
        }
        let Some(value) = event.get("value").map_or(Ok(None), |it| next.any(it))? else { return Ok(None) };
        if is("show_text") {
            return Ok(Some(Hover::Text(Some(value))));
        }
        if is("show_item") {
            return self.old_item(&value).map(|it| it.map(Hover::Item));
        }
        if !is("show_entity") {
            return Ok(None);
        }
        match self.old_entity(&value) {
            Err(Fault::Snbt | Fault::Syntax) => Ok(None),
            Err(Fault::Refused | Fault::Thrown | Fault::Json) if self.version >= V1_18 => Ok(None),
            entity => entity.map(|it| Some(Hover::Entity(it))),
        }
    }

    fn snbt(&self, text: &Text) -> Part<Compound> {
        self.left.set(self.left.get().checked_sub(text.as_bytes().len()).ok_or(Fault::Limit)?);
        compound(Dialect::V1_14.read(text)?)
    }

    fn old_item(&self, value: &Component) -> Part<Option<Item>> {
        let map = match self.snbt(&value.plain_text(None)?) {
            Err(Fault::Snbt) => return Ok(None),
            map => map?,
        };
        let count = if let Some(Tag::Byte(it)) = map.get("count") { i32::from(*it) } else { 0 };
        let tag = map.get("tag").and_then(Tag::as_compound).cloned();
        Ok(Some(Item { id: Identifier::of_text(&text_or_empty(&map, "id"))?, count, tag }))
    }

    fn old_entity(&self, value: &Component) -> Part<Entity> {
        let next = {
            let mut forks = self.forks.borrow_mut();
            let new = forks.len();
            let next = forks.get_mut(self.fork).map_or(0, |it| {
                if it.next == 0 {
                    it.next = new;
                }
                it.next
            });
            if next == new {
                forks.push(Fork::default());
            }
            next
        };
        let parts = Cell::new(self.forks.borrow().get(next).and_then(|it| it.parts));
        let text = value.plain_text(Some(&parts));
        if let Some(fork) = self.forks.borrow_mut().get_mut(next) {
            fork.parts = parts.get();
        }
        let map = self.snbt(&text?)?;
        let name = text_or_empty(&map, "name");
        self.left.set(self.left.get().checked_sub(name.as_bytes().len()).ok_or(Fault::Limit)?);
        let name = read_leniently(&name, |it| Self { fork: next, ..*self }.any(it))?;
        Ok(Entity {
            kind: Identifier::of_text(&text_or_empty(&map, "type"))?,
            id: parse_uuid(&text_or_empty(&map, "id")).ok_or(Fault::Thrown)?,
            name,
        })
    }
}

fn item(json: &Json) -> Part<Item> {
    let map = match json {
        Json::Object(it) => it,
        Json::Null | Json::Array(_) => return Err(Fault::Syntax),
        primitive => return Ok(Item { id: Identifier::of_text(&string(primitive)?)?, count: 1, tag: None }),
    };
    let id = Identifier::of_text(&only_string(map.get("id"))?)?;
    let count = match map.get("count") {
        None => 1,
        Some(it @ Json::Number(_)) => it.as_i64().ok_or(Fault::Thrown)? as i32,
        Some(_) => return Err(Fault::Syntax),
    };
    let tag = map.get("tag").map(|it| match Dialect::V1_14.read(&only_string(Some(it))?) {
        Err(Fault::Snbt) => Ok(None),
        tag => compound(tag?).map(Some),
    });
    Ok(Item { id, count, tag: tag.transpose()?.flatten() })
}

type Entries = Vec<(Text, Json)>;

fn put(map: &mut Entries, name: &str, value: Json) {
    map.push((name.into(), value));
}

/// `toJson`
pub(super) fn write(component: &Component, version: SerializerVersion) -> Part<Json> {
    if version == V1_6 {
        return write_oldest(component);
    }
    if let Some(text) = component.as_plain().filter(|_| version < V1_9) {
        return Ok(Json::Text(text.clone()));
    }
    let mut map = Vec::new();
    write_style(&component.style, version, &mut map)?;
    if !component.siblings.is_empty() {
        let extra = component.siblings.iter().map(|it| write(it, version)).collect::<Part<_>>()?;
        put(&mut map, "extra", Json::Array(extra));
    }
    write_content(&component.content, version, &mut map)?;
    Ok(Json::Object(Object::of(map)))
}

fn write_oldest(component: &Component) -> Part<Json> {
    let write = |it: &Component| match it.as_plain() {
        Some(text) => Ok(Json::Text(text.clone())),
        None => write_oldest(it),
    };
    let (mut map, style) = (Vec::new(), &component.style);
    if let Some(Color::Named(_)) = style.color {
        put(&mut map, "color", text_of_color(style));
    }
    let flags = [("bold", style.bold), ("italic", style.italic), ("underlined", style.underlined), ("obfuscated", style.obfuscated)];
    map.extend(flags.into_iter().filter_map(|(name, flag)| Some((name.into(), Json::Bool(flag?)))));
    match &component.content {
        Content::Text(it) if component.siblings.is_empty() => put(&mut map, "text", Json::Text(it.clone())),
        Content::Text(it) => {
            let siblings = component.siblings.iter().map(write);
            put(&mut map, "text", Json::Array(std::iter::once(Ok(Json::Text(it.clone()))).chain(siblings).collect::<Part<_>>()?));
        }
        Content::Translation(it) => {
            put(&mut map, "translate", Json::Text(it.key.clone()));
            let argument = |it: &Argument| match it {
                Argument::Text(it) => Ok(Json::Text(it.clone())),
                Argument::Bool(it) => Ok(Json::Bool(*it)),
                Argument::Number(it) => Ok(Json::Number(java::value_text(it).map_err(|_| Fault::Thrown)?.into())),
                Argument::Component(it) if matches!(it.content, Content::Text(_) | Content::Translation(_)) => write(it),
                Argument::Null | Argument::Component(_) => Err(Fault::Thrown),
            };
            match it.arguments.as_slice() {
                [] => {}
                [only @ Argument::Text(_)] => put(&mut map, "using", argument(only)?),
                all => put(&mut map, "using", Json::Array(all.iter().map(argument).collect::<Part<_>>()?)),
            }
        }
        _ => {}
    }
    Ok(Json::Object(Object::of(map)))
}

fn text_of_color(style: &Style) -> Json {
    Json::Text((&*style.color.map(Color::text).unwrap_or_default()).into())
}

fn write_style(style: &Style, version: SerializerVersion, map: &mut Entries) -> Part<()> {
    let is_new = version >= V1_16;
    let flags = [
        ("bold", style.bold),
        ("italic", style.italic),
        ("underlined", style.underlined),
        ("strikethrough", style.strikethrough),
        ("obfuscated", style.obfuscated),
    ];
    map.extend(flags.into_iter().filter_map(|(name, flag)| Some((name.into(), Json::Bool(flag?)))));
    if style.color.is_some_and(|it| is_new || matches!(it, Color::Named(_))) {
        put(map, "color", text_of_color(style));
    }
    if let Some(it) = style.insertion.as_ref().filter(|_| version >= V1_8) {
        put(map, "insertion", Json::Text(Text::clone(it)));
    }
    if let Some(it) = &style.click {
        let is_known = match it.action {
            ClickAction::TwitchUserInfo => version == V1_8,
            ClickAction::CopyToClipboard => is_new,
            _ => true,
        };
        if !is_known {
            return Err(Fault::Thrown);
        }
        let event = vec![("action".into(), Json::Text(it.action.name().into())), ("value".into(), Json::Text(it.value.clone()))];
        put(map, "clickEvent", Json::Object(Object::of(event)));
    }
    if let Some(it) = &style.hover {
        put(map, "hoverEvent", if is_new { write_hover(it, version)? } else { write_old_hover(it, version)? });
    }
    if let Some(it) = style.font.as_ref().filter(|_| is_new) {
        put(map, "font", Json::Text(it.as_str().into()));
    }
    Ok(())
}

fn write_old_hover(hover: &Hover, version: SerializerVersion) -> Part<Json> {
    let write_plain = |it: &Text| write(&it.clone().into(), version);
    let (action, value) = match hover {
        Hover::Text(it) => ("show_text", it.as_ref().map(|it| write(it, version)).transpose()?),
        Hover::Achievement(it) if version < V1_12 => ("show_achievement", Some(write_plain(it)?)),
        Hover::LegacyItem(it) => ("show_item", Some(write_plain(it)?)),
        Hover::LegacyEntity(it) if version >= V1_8 => ("show_entity", Some(write(it, version)?)),
        _ => return Err(Fault::Thrown),
    };
    Ok(event(action, "value", value))
}

/// Without what is null
fn event(action: &str, name: &str, value: Option<Json>) -> Json {
    let value = value.map(|it| (name.into(), it));
    Json::Object(Object::of([("action".into(), Json::Text(action.into()))].into_iter().chain(value).collect()))
}

fn write_hover(hover: &Hover, version: SerializerVersion) -> Part<Json> {
    let text = |it: &str| Json::Text(it.into());
    let (action, contents) = match hover {
        Hover::Text(it) => ("show_text", it.as_ref().map(|it| write(it, version)).transpose()?),
        Hover::Achievement(_) => ("show_achievement", None),
        Hover::Item(it) => {
            let mut item = vec![("id".into(), text(it.id.as_str()))];
            if it.count != 1 {
                put(&mut item, "count", Json::Number(it.count.to_string().into()));
            }
            if let Some(tag) = &it.tag {
                put(&mut item, "tag", Json::Text(Dialect::V1_14.write(&Tag::Compound(tag.clone()))?));
            }
            ("show_item", Some(Json::Object(Object::of(item))))
        }
        Hover::Entity(it) => {
            let mut entity = vec![("type".into(), text(it.kind.as_str())), ("id".into(), text(&java::uuid(it.id)))];
            if let Some(name) = &it.name {
                put(&mut entity, "name", write(name, version)?);
            }
            ("show_entity", Some(Json::Object(Object::of(entity))))
        }
        Hover::LegacyItem(_) | Hover::LegacyEntity(_) => return Err(Fault::Thrown),
    };
    Ok(event(action, "contents", contents))
}

fn write_content(content: &Content, version: SerializerVersion, map: &mut Entries) -> Part<()> {
    let text = |it: &Text| Json::Text(it.clone());
    match content {
        Content::Text(it) => put(map, "text", text(it)),
        Content::Translation(it) => {
            put(map, "translate", text(&it.key));
            if let Some(it) = it.fallback.as_ref().filter(|_| version >= V1_19_4) {
                put(map, "fallback", text(it));
            }
            if !it.arguments.is_empty() {
                let argument = |it: &Argument| match it {
                    Argument::Component(it) => write(it, version),
                    other => Ok(Json::Text(other.text()?)),
                };
                put(map, "with", Json::Array(it.arguments.iter().map(argument).collect::<Part<_>>()?));
            }
        }
        Content::Score(it) if version >= V1_8 => {
            let mut score = vec![("name".into(), text(&it.name)), ("objective".into(), text(&it.objective))];
            if let Some(value) = it.value.as_ref().filter(|_| version < V1_16) {
                put(&mut score, "value", text(value));
            }
            put(map, "score", Json::Object(Object::of(score)));
        }
        Content::Selector(it) if version >= V1_8 => {
            put(map, "selector", text(&it.selector));
            write_separator(it.separator.as_ref(), version, map)?;
        }
        Content::Keybind(it) if version >= V1_12 => put(map, "keybind", text(it)),
        Content::Nbt(it) if version >= V1_14 => {
            put(map, "nbt", text(&it.path));
            put(map, "interpret", Json::Bool(it.interpret));
            write_separator(it.separator.as_ref(), version, map)?;
            match &it.source {
                Source::Block(it) => put(map, "block", text(it)),
                Source::Entity(it) => put(map, "entity", text(it)),
                Source::Storage(it) if version >= V1_15 => put(map, "storage", Json::Text(it.as_str().into())),
                Source::Storage(_) => return Err(Fault::Thrown),
            }
        }
        _ => return Err(Fault::Thrown),
    }
    Ok(())
}

fn write_separator(separator: Option<&Component>, version: SerializerVersion, map: &mut Entries) -> Part<()> {
    if let Some(it) = separator.filter(|_| version >= V1_17) {
        put(map, "separator", write(it, version)?);
    }
    Ok(())
}
