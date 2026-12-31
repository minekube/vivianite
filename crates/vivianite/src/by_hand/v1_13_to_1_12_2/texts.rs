//! Texts that the client calls something else, or doesn't know

use crate::data::tables::{LANGUAGE_1_12, LANGUAGE_1_13_TO_1_12, TRANSLATIONS_1_13};
use crate::json::{Json, Object};
use crate::nbt::Text;
use crate::rewriter::text::{OldTexts, process_json};
use crate::rewriter::{Rewriters, Rules};
use crate::text::convert;
use crate::{Context, Error, java};

// Instead of: Protocol1_13To1_12_2.At59.handleTranslate/2 #7c8cef14
pub(crate) fn translate(object: &mut Object, key: &str) -> Result<(), Error> {
    // Java writes a key that stays the same again, which changes nothing
    if let Some(old) = TRANSLATIONS_1_13.get(key).or_else(|| LANGUAGE_1_13_TO_1_12.get(key)) {
        object.put("translate", Json::Text(Text::from(old)));
    }
    Ok(())
}

/// For texts that become a string of letters and colors
struct ToLegacy;

// Instead of: Protocol1_13To1_12_2.At68.handleTranslate/2 #718e8bd4
// Instead of: Protocol1_13To1_12_2.translatableToLegacyRewriter/0 #10245ca0
pub(crate) fn to_legacy() -> Rules {
    &ToLegacy
}

impl Rewriters for ToLegacy {
    fn is_backwards(&self) -> bool {
        true
    }

    fn old_texts(&self) -> Option<OldTexts> {
        Some(OldTexts { input: None, output: None })
    }

    /// Gives the text in English
    fn handle_translate_json(&self, _: Rules, object: &mut Object, key: &str) -> Result<(), Error> {
        let is_same = || LANGUAGE_1_12.new_name(key).filter(|it| *it == key && LANGUAGE_1_12.text(key).is_some());
        if let Some(old) = TRANSLATIONS_1_13.get(key).or_else(|| LANGUAGE_1_13_TO_1_12.get(key)).or_else(is_same) {
            object.put("translate", Json::Text(Text::from(LANGUAGE_1_12.text(old).unwrap_or(old))));
        }
        Ok(())
    }
}

/// `jsonToLegacy` of a string: what can't be read is nothing
pub(crate) fn json_to_legacy(context: &mut Context<'_>, text: &Text) -> Result<Text, Error> {
    let mut read = || {
        let mut json = Json::parse(&text.to_utf8())?;
        if matches!(json, Json::Null) {
            return Ok(Text::default());
        }
        process_json(to_legacy(), context, Some(&mut json))?;
        convert::json_to_legacy(&json)
    };
    match read() {
        Err(error) if java::is_caught(&error, true) => Ok(Text::default()),
        result => result,
    }
}
