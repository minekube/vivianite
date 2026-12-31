//! Beds have a color since 1.12, and there are no achievements anymore
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_11_1to1_12/data/ChatItemRewriter.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_11_1to1_12/data/TranslateRewriter.java

use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::chunk_1_9_3;
use crate::generated::v1_11_1_to_1_12::achievement_translations1_12::{get, is_special};
use crate::java::{self, NULL};
use crate::json::{Json, Object};
use crate::nbt::{Compound, Tag};
use crate::rewriter::text::{OldTexts, process_json, text_of};
use crate::rewriter::{Rewriters, Rules};
use crate::text::SerializerVersion;
use crate::text::convert::read_old_item;
use crate::{Context, Error, Wrapper};

// Needs: AchievementTranslations1_12.get/1
// Needs: AchievementTranslations1_12.isSpecial/1

// Instead of: Protocol1_11_1To1_12.registerPackets/0 LEVEL_CHUNK #98d5a877
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let chunk = wrapper.passthrough(chunk_1_9_3(environment))?;
    for (section_y, section) in (0..).zip(&chunk.sections) {
        let Some(section) = section else { continue };
        for place in section.blocks.places_of(BLOCKS_PER_SECTION, |it| it >> 4 == 26) {
            let [x, y, z] = [place & 0xF, place >> 8, place >> 4 & 0xF].map(|it| it as i32);
            let mut tag = Compound::new();
            // Red, as they were before
            tag.put("color", Tag::Int(14));
            tag.put("x", Tag::Int(x.wrapping_add(chunk.x << 4)));
            tag.put("y", Tag::Int(y + (section_y << 4)));
            tag.put("z", Tag::Int(z.wrapping_add(chunk.z << 4)));
            tag.put("id", Tag::String("minecraft:bed".into()));
            chunk.block_entities.push(Some(tag));
        }
    }
    Ok(())
}

// Instead of: TranslateRewriter.toClient/2 #8c6b30a6
pub(crate) fn to_client(context: &mut Context<'_>, element: &mut Json) -> Result<(), Error> {
    if let Json::Object(object) = element
        && let Some(key) = object.get("translate")
        && text_of(key)?.starts_with("chat.type.achievement")
    {
        return process_json(achievements(), context, Some(element));
    }
    Ok(())
}

/// Items that are shown in a text have the NBT of 1.8
// Instead of: ChatItemRewriter.toClient/1 #95cd5457
pub(crate) fn shown_items(element: &mut Json) -> Result<(), Error> {
    let object = match element {
        Json::Array(all) => return all.iter_mut().try_for_each(shown_items),
        Json::Object(object) => object,
        _ => return Ok(()),
    };
    if object.get("hoverEvent").is_none() {
        let inside = if object.get("extra").is_some() || object.get("translate").is_none() { "extra" } else { "with" };
        return object.get_mut(inside).map_or(Ok(()), shown_items);
    }
    let Some(Json::Object(event)) = object.get_mut("hoverEvent") else { return Ok(()) };
    let (Some(action), Some(value)) = (event.get("action"), event.get("value")) else { return Ok(()) };
    if text_of(action)? != "show_item" {
        return Ok(());
    }
    let item = match read_old_item(value, SerializerVersion::V1_8) {
        // Java leaves what it can't read as it is
        Err(error) if java::is_caught(&error, true) => return Ok(()),
        item => item?,
    };
    event.put("value", Json::Text(SerializerVersion::V1_12.to_snbt(&Tag::Compound(item))?));
    Ok(())
}

struct Achievements;

// Instead of: TranslateRewriter.At33.handleTranslate/2 #4d959547
// Instead of: TranslateRewriter.At33.handleHoverEvent/2 #4d462756
pub(crate) fn achievements() -> Rules {
    &Achievements
}

impl Rewriters for Achievements {
    fn is_backwards(&self) -> bool {
        false
    }

    fn old_texts(&self) -> Option<OldTexts> {
        Some(OldTexts { input: None, output: None })
    }

    fn handle_translate_json(&self, _: Rules, object: &mut Object, key: &str) -> Result<(), Error> {
        if let Some(text) = get(key)? {
            object.put("translate", Json::Text(text.into()));
        }
        Ok(())
    }

    fn before_json_hover_event(&self, event: &mut Object) -> Result<(), Error> {
        if event.get("action").map(text_of).transpose()?.as_deref() != Some("show_achievement") {
            return Ok(());
        }
        let value = event.get("value").map(|it| SerializerVersion::V1_9.read_json(it)).transpose()?.flatten().ok_or(NULL)?;
        let value = value.plain_text(None)?.to_utf8().into_owned();
        event.put("action", text("show_text"));
        event.put(
            "value",
            if get(&value)?.is_some() {
                shown(&value)?
            } else {
                object(vec![("text", text("Invalid statistic/achievement!")), ("color", text("red"))])
            },
        );
        Ok(())
    }
}

fn text(it: &str) -> Json {
    Json::Text(it.into())
}

fn object(all: Vec<(&str, Json)>) -> Json {
    Json::Object(Object::of(all.into_iter().map(|(name, it)| (name.into(), it)).collect()))
}

fn shown(name: &str) -> Result<Json, Error> {
    let line = || object(vec![("text", text("\n"))]);
    let translated = ("translate", text(name));
    let kind = |of: &str| object(vec![("translate", text(&format!("stats.tooltip.type.{of}"))), ("italic", Json::Bool(true))]);
    Ok(Json::Array(if name.starts_with("achievement") {
        let color = if is_special(name)? { "dark_purple" } else { "green" };
        let description = object(vec![("translate", text(&format!("{name}.desc")))]);
        vec![text(""), object(vec![translated, ("color", text(color))]), line(), kind("achievement"), line(), description]
    } else if name.starts_with("stat") {
        vec![text(""), object(vec![translated, ("color", text("gray"))]), line(), kind("statistic")]
    } else {
        vec![text(""), object(vec![]), line(), object(vec![])]
    }))
}
