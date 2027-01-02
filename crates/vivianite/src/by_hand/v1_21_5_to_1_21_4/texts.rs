//! An item that a text shows gets its `contents` back

use crate::generated::v1_21_5_to_1_21_4::RULES;
use crate::nbt::{Compound, Tag};
use crate::rewriter::text::handle_show_item;
use crate::{Context, Error, java};

/// The event keeps the name and the amount besides its contents. In Java both have the same name, so a new name is in both of them.
// Instead of: ComponentRewriter1_21_5.updateShowItemHover/2 #5dcac759
pub(crate) fn update_show_item_hover(context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
    let mut contents = Compound::new();
    event.put("contents", Tag::Byte(0));
    if let Some(count) = event.get("count").filter(|it| java::is_number(it)) {
        contents.put("count", count.clone());
    }
    if let Some(id @ Tag::String(_)) = event.get("id") {
        contents.put("id", id.clone());
    }
    if let Some(components @ Tag::Compound(_)) = event.remove("components") {
        contents.put("components", components);
    }
    handle_show_item(RULES, context, &mut contents)?;
    if let Some(id) = contents.get("id") {
        event.put("id", id.clone());
    }
    event.put("contents", Tag::Compound(contents));
    Ok(())
}
