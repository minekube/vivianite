//! Items that are shown in a text, and the titles of menus

use super::items::lines_to_json;
use crate::java;
use crate::json::{Json, Object};
use crate::nbt::Tag;
use crate::rewriter::text::OldTexts;
use crate::rewriter::{Rewriters, Rules};
use crate::text::SerializerVersion;
use crate::text::convert::read_old_item;
use crate::{Context, Error};

// Instead of: ComponentRewriter1_14.handleHoverEvent/2 #9e2bdfb6
pub(crate) fn hover_event(_: &mut Context<'_>, event: &mut Object) -> Result<(), Error> {
    if event.get("action").and_then(Json::as_text).as_deref() != Some("show_item") {
        return Ok(());
    }
    let Some(value) = event.get("value") else { return Ok(()) };
    match with_lines_as_json(value) {
        Ok(value) => event.put("value", value),
        // Java leaves what it can't read or write as it is
        Err(error) if java::is_caught(&error, true) => {}
        Err(error) => return Err(error),
    }
    Ok(())
}

fn with_lines_as_json(value: &Json) -> Result<Json, Error> {
    let mut tag = read_old_item(value, SerializerVersion::V1_13)?;
    if let Some(Tag::Compound(of_item)) = tag.get_mut("tag")
        && let Some(Tag::Compound(display)) = of_item.get_mut("display")
    {
        lines_to_json(display)?;
    }
    let text = SerializerVersion::V1_14.to_snbt(&Tag::Compound(tag))?;
    Ok(Json::Array(vec![Json::Object(Object::of(vec![("text".into(), Json::Text(text))]))]))
}

struct Titles;

// Instead of: ItemPacketRewriter1_14.At50.handleTranslate/2 #6bad96a4
// Instead of: ItemPacketRewriter1_14.COMPONENT_REWRITER/0 #10245ca0
pub(crate) fn titles() -> Rules {
    &Titles
}

impl Rewriters for Titles {
    fn is_backwards(&self) -> bool {
        false
    }

    fn old_texts(&self) -> Option<OldTexts> {
        Some(OldTexts { input: None, output: None })
    }

    /// Menus lost the end of their names
    fn handle_translate_json(&self, _: Rules, object: &mut Object, key: &str) -> Result<(), Error> {
        if key.starts_with("block.")
            && let Some(name) = key.strip_suffix(".name")
        {
            object.put("translate", Json::Text(name.into()));
        }
        Ok(())
    }
}
