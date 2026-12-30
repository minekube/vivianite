use crate::by_hand::v1_20_3_to_1_20_5::texts::to_data;
use crate::generated::v1_20_5_to_1_20_3::RULES;
use crate::item::Item;
use crate::java::{NULL, Tags};
use crate::nbt::{Compound, Tag};
use crate::rewriter::{item, text};
use crate::text::{SerializerVersion, convert};
use crate::{Context, Error};

// Instead of: ComponentRewriter1_20_5.handleShowItem/3 #1c6bff95
pub(crate) fn show_item(context: &mut Context<'_>, tag: &mut Compound, components: Option<&mut Compound>) -> Result<(), Error> {
    let Some(components) = components else { return text::show_item(RULES, context, tag, None) };
    text::show_item(RULES, context, tag, Some(components))?;
    let new = to_data(context, components)?;
    if new.iter().next().is_none() {
        return Ok(());
    }
    let id = RULES.data().items.as_ref().and_then(|it| it.id(&tag.text("id")?)).unwrap_or(-1);
    let mut new = Item { components: new, ..Item::new(id, 1) };
    item::to_client(RULES, context, &mut new, false)?;
    if let Some(own) = new.tag {
        tag.remove("components").ok_or(NULL)?;
        let snbt = SerializerVersion::V1_20_3.to_snbt(&Tag::Compound(own))?;
        tag.put("tag", convert::trim_strings(Tag::String(snbt)));
    }
    Ok(())
}
