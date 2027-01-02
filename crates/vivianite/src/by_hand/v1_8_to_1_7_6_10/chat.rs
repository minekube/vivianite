//! Texts with more than one line, and items in them
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/data/ChatNewlineRewriter.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/data/ChatItemRewriter.java

use super::items;
use crate::generated::v1_8_to_1_7_6_10::chat_item_rewriter::NAME_TO_ID;
use crate::item::Item;
use crate::java::{self, Tags};
use crate::json::{Json, Object};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Tag, Text};
use crate::packets::clientbound_play_1_7_2_5::CHAT;
use crate::rewriter::item::ItemToClient;
use crate::rewriter::text::text_of;
use crate::text::SerializerVersion;
use crate::text::convert::read_old_item;
use crate::types::{BYTE, COMPONENT};
use crate::{Context, Error, ErrorKind, Wrapper};

// Needs: ChatItemRewriter.NAME_TO_ID

const ABOVE_HOTBAR: i8 = 2;

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 CHAT #bf33dc8e
pub(crate) fn chat(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut text = wrapper.read(COMPONENT)?;
    if wrapper.read(BYTE)? == ABOVE_HOTBAR {
        wrapper.cancel();
        return Ok(());
    }
    shown_items(context, &mut text, SerializerVersion::V1_7, items::to_client)?;
    // Without a line that ends it is always one
    if has_lines(&text) {
        let lines = Splitter { left: MAX_COPIED }.split(&text, &Style::default())?;
        if lines.len() > 1 {
            wrapper.cancel();
            for line in lines {
                let mut packet = Wrapper::new(CHAT);
                packet.write(COMPONENT, Json::Object(line));
                context.send(packet)?;
            }
            return Ok(());
        }
    }
    wrapper.write(COMPONENT, text);
    Ok(())
}

/// `ChatItemRewriter.toClient`, for the step from 1.9 to 1.8 too
pub(crate) fn shown_items(
    context: &mut Context<'_>,
    element: &mut Json,
    client: SerializerVersion,
    to_client: ItemToClient,
) -> Result<(), Error> {
    let object = match element {
        Json::Array(all) => return all.iter_mut().try_for_each(|it| shown_items(context, it, client, to_client)),
        Json::Object(object) => object,
        _ => return Ok(()),
    };
    if let Some(Json::Object(event)) = object.get_mut("hoverEvent") {
        shown_item(context, event, client, to_client)?;
    }
    if let Some(extra) = object.get_mut("extra") {
        shown_items(context, extra, client, to_client)?;
    }
    if object.get("translate").is_some()
        && let Some(with) = object.get_mut("with")
    {
        shown_items(context, with, client, to_client)?;
    }
    Ok(())
}

/// `handleHoverEvent`
fn shown_item(context: &mut Context<'_>, event: &mut Object, client: SerializerVersion, to_client: ItemToClient) -> Result<(), Error> {
    let (Some(action), Some(value)) = (event.get("action"), event.get("value")) else { return Ok(()) };
    if text_of(action)? != "show_item" {
        return Ok(());
    }
    let mut shown = match read_old_item(value, SerializerVersion::V1_8) {
        // Clients show that it is no item
        Err(error) if java::is_caught(&error, true) => return Ok(()),
        other => other?,
    };
    let number = shown.number_tag("id").map_or(0, |it| java::tag_to_short(it).into());
    let id = shown.text_tag("id").and_then(|it| java::find(&NAME_TO_ID, strip_minecraft_namespace(&it.to_utf8()))).unwrap_or(number);
    let data = shown.number_tag("Damage").map_or(0, java::tag_to_short);
    let mut item = Item { id, amount: 1, data, tag: shown.compound("tag").cloned(), ..Item::default() };
    to_client(context, &mut item, false)?;
    shown.put("id", Tag::Int(item.id));
    shown.put("Damage", Tag::Short(item.data));
    if let Some(tag) = item.tag {
        shown.put("tag", Tag::Compound(tag));
    }
    event.put("value", Json::Text(client.to_snbt(&Tag::Compound(shown))?));
    Ok(())
}

fn has_lines(text: &Json) -> bool {
    match text {
        Json::Text(it) => it.as_bytes().contains(&b'\n'),
        Json::Array(all) => all.iter().any(has_lines),
        Json::Object(object) => object.iter().any(|it| has_lines(it.1)),
        _ => false,
    }
}

const STYLE_KEYS: [&str; 9] =
    ["color", "bold", "italic", "underlined", "strikethrough", "obfuscated", "clickEvent", "hoverEvent", "insertion"];

/// Each part of a line gets a copy of its style. So much can be copied for one message, in about bytes.
const MAX_COPIED: usize = 16 * 1024 * 1024;

#[derive(Clone, Default)]
struct Style {
    object: Object,
    size: usize,
}

fn size(json: &Json) -> usize {
    let inside = match json {
        Json::Text(it) => it.as_bytes().len(),
        Json::Number(it) => it.len(),
        Json::Array(all) => all.iter().map(size).sum(),
        Json::Object(object) => object.iter().map(|it| it.0.as_bytes().len() + size(it.1)).sum(),
        _ => 0,
    };
    inside + 32
}

struct Splitter {
    left: usize,
}

impl Splitter {
    fn copies(&mut self, size: usize) -> Result<(), Error> {
        self.left = self.left.checked_sub(size + 32).ok_or(ErrorKind::Limit("the lines of a text"))?;
        Ok(())
    }

    /// `mergeStyle`
    fn merged(&mut self, style: &Style, object: &Object) -> Result<Style, Error> {
        self.copies(style.size)?;
        let mut merged = style.clone();
        for key in STYLE_KEYS {
            if let Some(it) = object.get(key) {
                let size = size(it) + key.len();
                self.copies(size)?;
                merged.object.put(key, it.clone());
                merged.size += size;
            }
        }
        Ok(merged)
    }

    /// `rootStyle`: what is first in an array is above the others
    fn style_of_first(&mut self, style: &Style, element: &Json) -> Result<Style, Error> {
        match element {
            Json::Object(object) => self.merged(style, object),
            Json::Array(all) => match all.iter().find(|it| **it != Json::Null) {
                Some(first) => self.style_of_first(style, first),
                None => self.merged(style, &Object::default()),
            },
            _ => self.merged(style, &Object::default()),
        }
    }

    /// `copyComponentWithoutExtra`
    fn without_extra(&mut self, object: &Object, style: &Style) -> Result<Option<Object>, Error> {
        self.copies(style.size)?;
        let mut component = style.object.clone();
        for (key, value) in object.iter().filter(|it| *it.0 != *"extra" && !STYLE_KEYS.iter().any(|key| *it.0 == **key)) {
            self.copies(size(value))?;
            component.put(&key.to_utf8(), value.clone());
        }
        Ok(Some(component).filter(|it| it.len() != style.object.len()))
    }

    /// Each line of a plain text with the style
    fn lines(&mut self, text: &Json, style: &Style) -> Result<Vec<Object>, Error> {
        let text = match text {
            Json::Text(text) => text.clone(),
            other => Text::from(&*text_of(other)?),
        };
        let mut lines = Vec::new();
        for line in text.as_bytes().split(|it| *it == b'\n') {
            self.copies(style.size + line.len())?;
            let mut piece = style.object.clone();
            piece.put("text", Json::Text(Text::from_bytes(line.to_vec())));
            lines.push(piece);
        }
        Ok(lines)
    }

    /// `splitChatComponentByNewline`
    fn split(&mut self, element: &Json, style: &Style) -> Result<Vec<Object>, Error> {
        let mut lines = Lines::default();
        match element {
            Json::Null => {}
            Json::Array(all) => {
                let mut of_first = None;
                for child in all {
                    let parts = self.split(child, of_first.as_ref().unwrap_or(style))?;
                    lines.add(parts);
                    if of_first.is_none() && *child != Json::Null {
                        of_first = Some(self.style_of_first(style, child)?);
                    }
                }
            }
            Json::Object(object) => {
                let style = self.merged(style, object)?;
                let text = object.get("text");
                let extra = object.get("extra").and_then(|it| if let Json::Array(all) = it { Some(all.as_slice()) } else { None });
                let extra = extra.unwrap_or_default();
                if text.is_none() {
                    let base = self.without_extra(object, &style)?;
                    if extra.is_empty() {
                        return Ok(vec![base.unwrap_or(style.object)]);
                    }
                    lines.line.extend(base);
                }
                for part in text.into_iter().chain(extra) {
                    let parts = match part {
                        Json::Null => continue,
                        Json::Array(_) | Json::Object(_) => self.split(part, &style)?,
                        plain => self.lines(plain, &style)?,
                    };
                    lines.add(parts);
                }
            }
            plain => return self.lines(plain, style),
        }
        lines.end();
        Ok(lines.done)
    }
}

/// Lines that are put together of parts
#[derive(Default)]
struct Lines {
    done: Vec<Object>,
    line: Vec<Object>,
}

impl Lines {
    /// Between two of them a line ends
    fn add(&mut self, parts: Vec<Object>) {
        for (index, part) in parts.into_iter().enumerate() {
            if index > 0 {
                self.end();
            }
            self.line.push(part);
        }
    }

    /// `mergeLine`
    fn end(&mut self) {
        let mut parts = std::mem::take(&mut self.line);
        let line = if parts.len() == 1 { parts.pop() } else { None };
        if let Some(line) = line {
            self.done.push(line);
        } else if !parts.is_empty() {
            let mut merged = Object::default();
            merged.put("text", Json::Text(Text::default()));
            merged.put("extra", Json::Array(parts.into_iter().map(Json::Object).collect()));
            self.done.push(merged);
        }
    }
}
