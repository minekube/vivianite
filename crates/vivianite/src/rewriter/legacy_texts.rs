//! Texts with signs for colors, as titles of boss bars and pages of books are in 1.8
// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/utils/ChatUtil.java

use super::text::{OldTexts, process_json};
use super::{Rewriters, Rules};
use crate::data::tables::LANGUAGE_1_12;
use crate::json::{Json, Object};
use crate::nbt::Text;
use crate::text::convert::json_to_legacy;
use crate::{Context, Error};

struct Legacy;

/// Without a protocol
const LEGACY: Rules = &Legacy;

impl Rewriters for Legacy {
    fn is_backwards(&self) -> bool {
        false
    }

    fn old_texts(&self) -> Option<OldTexts> {
        Some(OldTexts { input: None, output: None })
    }

    /// The names that the client has are those of 1.12
    fn handle_translate_json(&self, _: Rules, object: &mut Object, key: &str) -> Result<(), Error> {
        if let Some(text) = LANGUAGE_1_12.text(key) {
            object.put("translate", Json::Text(text.into()));
        }
        Ok(())
    }
}

/// What Java can't turn into such a text is an empty one
pub(crate) fn json_to_text(context: &mut Context<'_>, json: &mut Json) -> Result<Text, Error> {
    match json {
        Json::Null => return Ok(Text::default()),
        Json::Array(all) if all.is_empty() => return Ok(Text::default()),
        Json::Object(all) if all.len() == 0 => return Ok(Text::default()),
        Json::Array(_) | Json::Object(_) => {}
        json => return Ok(json.as_text().map(|it| Text::from(&*it)).unwrap_or_default()),
    }
    let text = match process_json(LEGACY, context, Some(json)).and_then(|()| json_to_legacy(json)) {
        Err(error) if crate::java::is_caught(&error, true) => return Ok(Text::default()),
        text => text?,
    };
    let mut rest = text.as_bytes();
    for _ in 0..10 {
        rest = rest.strip_prefix("§f".as_bytes()).unwrap_or(rest);
    }
    Ok(Text::from_bytes(rest.to_vec()))
}

/// The same with a string that has the JSON inside
pub(crate) fn json_text_to_text(context: &mut Context<'_>, json: &str) -> Result<Text, Error> {
    if json.is_empty() || json == "null" {
        return Ok(Text::default());
    }
    match Json::parse(json) {
        Err(error) if crate::java::is_caught(&error, true) => Ok(Text::default()),
        json => json_to_text(context, &mut json?),
    }
}
