//! The lines of an item are JSON since 1.14

use crate::generated::v1_13_2_to_1_14::RULES;
use crate::item::Item;
use crate::java::Tags;
use crate::nbt::{Compound, Tag, TagKind};
use crate::rewriter::item::{self, backup_name};
use crate::text::convert::{json_text_to_legacy, legacy_to_json_text};
use crate::{Context, Error};

fn display_of(item: &mut Item) -> Option<&mut Compound> {
    item.tag.as_mut()?.get_mut("display")?.as_compound_mut()
}

// Instead of: ItemPacketRewriter1_14.handleItemToClient/2 #95c2c6ea
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    item::base_to_client(RULES, context, item, false)?;
    display_of(item).map_or(Ok(()), lines_to_json)
}

pub(super) fn lines_to_json(display: &mut Compound) -> Result<(), Error> {
    let Some(lines) = display.list_of("Lore", TagKind::String).cloned() else { return Ok(()) };
    display.put(backup_name(RULES, "Lore"), Tag::List(lines));
    each_line(display, |line| legacy_to_json_text(line, true))
}

// Instead of: ItemPacketRewriter1_14.handleItemToServer/2 #e825d8ed
pub(crate) fn to_server(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    item::base_to_server(RULES, context, item)?;
    let Some(display) = display_of(item) else { return Ok(()) };
    if display.list_of("Lore", TagKind::String).is_none() {
        return Ok(());
    }
    if let Some(lines @ Tag::List(_)) = display.remove(&backup_name(RULES, "Lore")) {
        display.put("Lore", lines);
        return Ok(());
    }
    each_line(display, json_text_to_legacy)
}

fn each_line(display: &mut Compound, change: impl Fn(&crate::nbt::Text) -> Result<crate::nbt::Text, Error>) -> Result<(), Error> {
    for line in display.list_of_mut("Lore", TagKind::String).into_iter().flat_map(|it| it.iter_mut()) {
        if let Tag::String(text) = line {
            let text = change(text)?;
            *line = Tag::String(text);
        }
    }
    Ok(())
}
