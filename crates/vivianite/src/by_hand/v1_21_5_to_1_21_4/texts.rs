//! An item that a text shows gets its `contents` back

use crate::generated::v1_21_5_to_1_21_4::RULES;
use crate::nbt::{Compound, Tag};
use crate::rewriter::nbt;
use crate::{Context, Error, java};

/// The event keeps the name and the amount besides its contents. In Java both have the same name, so a new name is in both of them.
// Instead of: ComponentRewriter1_21_5.updateShowItemHover/2 #6d1ef31e
pub(crate) fn update_show_item_hover(context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
    let mut contents = Compound::new();
    event.put("contents", Tag::Byte(0));
    if let Some(count) = event.get("count").filter(|it| java::is_number(it)) {
        contents.put("count", count.clone());
    }
    if let Some(id @ Tag::String(_)) = event.get("id") {
        contents.put("id", id.clone());
    }
    let mut components = nbt::compound(event, "components").map(std::mem::take);
    RULES.handle_show_item(RULES, context, &mut contents, components.as_mut())?;
    if let Some(id) = contents.get("id") {
        event.put("id", id.clone());
    }
    if let Some(components) = components {
        event.remove("components");
        contents.put("components", Tag::Compound(components));
    }
    event.put("contents", Tag::Compound(contents));
    Ok(())
}
