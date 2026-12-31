//! The lines of an item are JSON since 1.14

use crate::data::tables::{LANGUAGE_1_12, TRANSLATIONS_1_14};
use crate::generated::v1_14_to_1_13_2::RULES;
use crate::item::Item;
use crate::java::{NULL, Tags};
use crate::nbt::{Tag, TagKind, Text};
use crate::rewriter::{self, old_enchantments, tagged_item};
use crate::text::{NO_TEXT, SerializerVersion, WRONG_SYNTAX};
use crate::{Context, Error};

// Instead of: BlockItemPacketRewriter1_14.handleItemToClient/2 #0198d556
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    rewriter::item::base_to_client(RULES, context, item, false)?;
    lines_to_client(item)?;
    old_enchantments::to_client(RULES, item)
}

fn lines_to_client(item: &mut Item) -> Result<(), Error> {
    // It goes on as an item that doesn't remember them
    let texts = item.read_texts.take();
    let Some(Tag::Compound(display)) = item.tag.as_mut().and_then(|it| it.get_mut("display")) else { return Ok(()) };
    let Some(lines) = texts.and_then(|it| it.lore) else { return Ok(()) };
    let raw = Tag::List(display.list_of("Lore", TagKind::String).ok_or(NULL)?.clone());
    tagged_item::save(RULES, display, "Lore", raw);
    let written = display.list_of_mut("Lore", TagKind::String).ok_or(NULL)?;
    let translate = |key: &Text| {
        let key = key.to_utf8();
        LANGUAGE_1_12.text(&key).or_else(|| TRANSLATIONS_1_14.get(&key)).map(Text::from)
    };
    let mut index = 0;
    for line in &lines {
        match SerializerVersion::V1_12.read_json(line) {
            Ok(None) => {
                written.remove(index).ok_or(NULL)?;
            }
            Ok(Some(text)) => {
                *written.iter_mut().nth(index).ok_or(NULL)? = Tag::String(text.to_legacy(&translate)?);
                index += 1;
            }
            Err(error) if [WRONG_SYNTAX, NO_TEXT].contains(error.kind()) => {
                display.remove("Lore");
                return Ok(());
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
