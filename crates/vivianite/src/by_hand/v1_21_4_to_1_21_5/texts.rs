//! An item that a text shows has no `contents` anymore

use crate::generated::v1_21_4_to_1_21_5::RULES;
use crate::nbt::{Compound, Tag};
use crate::rewriter::{nbt, text::convert_legacy_item};
use crate::{Context, Error};

/// The event and what was in it have the same name in Java, so a new name is in both of them
// Instead of: ComponentRewriter1_21_5.updateShowItemHover/2 #adfb7e00
pub(crate) fn update_show_item_hover(context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
    convert_legacy_item(RULES, event)?;
    let mut contents = match event.remove("contents") {
        Some(Tag::Compound(contents)) => contents,
        Some(id @ Tag::String(_)) => {
            event.put("id", id);
            return Ok(());
        }
        _ => return Ok(()),
    };
    for name in ["count", "id"] {
        if let Some(tag) = contents.get(name) {
            event.put(name, tag.clone());
        }
    }
    let mut components = nbt::compound(&mut contents, "components").map(std::mem::take);
    RULES.handle_show_item(RULES, context, &mut contents, components.as_mut())?;
    if let Some(id) = contents.remove("id") {
        event.put("id", id);
    }
    if let Some(components) = components {
        event.put("components", Tag::Compound(components));
    }
    Ok(())
}
