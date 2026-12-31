use super::data::max_stack_size;
use crate::generated::v1_20_3_to_1_20_5::RULES;
use crate::generated::v1_20_3_to_1_20_5::block_item_packet_rewriter1_20_5 as rewriter;
use crate::generated::v1_20_3_to_1_20_5::structured_data_converter::{self, StructuredDataConverter};
use crate::item::components::{CUSTOM_DATA, MAX_STACK_SIZE, RARITY};
use crate::item::rewrite::{Rewriting, Role};
use crate::item::{Component, Data, Entries, Item};
use crate::java::{NULL, Tags};
use crate::nbt::{Compound, Tag, TagKind};
use crate::rewriter::item::lookup;
use crate::types::VAR_INT;
use crate::{Context, Error};

// Instead of: BlockItemPacketRewriter1_20_5.handleItemToClient/2 #ee9c8985
// Needs: BlockItemPacketRewriter1_20_5.toStructuredItem/3
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    if item.is_hole() {
        *item = Item::default();
        return Ok(());
    }
    let mut new = rewriter::to_structured_item_2(context, item, false)?;
    // The original as custom data, to be used again for creative clients as well
    if let Some(mut tag) = item.tag.take() {
        tag.put(RULES.backup_name(), Tag::Byte(1));
        new.components.set(&CUSTOM_DATA, Data::Compound(tag), lookup(RULES, true));
    }
    structured_to_client(context, &mut new)?;
    *item = new;
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_20_5.handleStructuredItemToClient/2 #a613f532
// Needs: BlockItemPacketRewriter1_20_5.appendItemDataFixComponents/2
pub(crate) fn structured_to_client(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    rewriter::append_item_data_fix_components(context, item)?;
    if context.route().settings().handle_invalid_item_count && item.amount > max_stack_size(item.id) {
        item.components.put_value(&MAX_STACK_SIZE, VAR_INT, &item.amount)?;
    }
    item.set_id(RULES.new_item(item.id).unwrap_or(-1))
}

// Instead of: BlockItemPacketRewriter1_20_5.handleItemToServer/2 #a24426f0
pub(crate) fn to_server(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_empty() {
        *item = Item::hole();
        return Ok(());
    }
    item.id = Rewriting { rules: RULES, to_client: false }.id(Role::Item, item.id).unwrap_or(-1);
    to_old_item(context, item, &StructuredDataConverter { backup_inconvertible_data: false })
}

/// Starts with the custom data and adds the rest on top, or gives back the original of the item
// Instead of: BlockItemPacketRewriter1_20_5.toOldItem/3 #34786960
pub(crate) fn to_old_item(context: &mut Context<'_>, item: &mut Item, converter: &StructuredDataConverter) -> Result<(), Error> {
    let mut components = std::mem::take(&mut item.components);
    item.amount = i32::from(item.amount as i8);
    let custom = components.take_compound(&CUSTOM_DATA)?;
    let has_custom = custom.is_some();
    let mut tag = custom.unwrap_or_default();
    let is_original = !converter.backup_inconvertible_data && has_custom && tag.remove(RULES.backup_name()).is_some();
    if !is_original {
        write_to_tag(context, converter, &mut components, &mut tag)?;
    }
    item.tag = Some(tag).filter(|it| is_original || !it.is_empty());
    Ok(())
}

// Instead of: StructuredDataConverter.writeToTag/3 #5e23efe3
// Needs: StructuredDataConverter.converters/0
pub(crate) fn write_to_tag(
    context: &mut Context<'_>,
    converter: &StructuredDataConverter,
    components: &mut Entries,
    tag: &mut Compound,
) -> Result<(), Error> {
    let kinds: Vec<_> = components.iter().filter(|it| !matches!(it.data, Data::Removed)).map(|it| it.kind).collect();
    for kind in kinds {
        // The only one that doesn't look at a value it doesn't save
        if !converter.backup_inconvertible_data && std::ptr::eq(kind, &RARITY) {
            continue;
        }
        structured_data_converter::convert(converter, context, kind, components, tag)?;
    }
    Ok(())
}

// Instead of: StructuredDataConverter.itemToTag/2 #0ade870b
// Needs: StructuredDataConverter.toMappedItemName/1
pub(crate) fn item_to_tag(context: &mut Context<'_>, this: &StructuredDataConverter, item: Option<&Item>) -> Result<Compound, Error> {
    let mut saved = Compound::new();
    let Some(item) = item.filter(|it| !it.is_hole()) else {
        saved.put("id", Tag::String("air".into()));
        return Ok(saved);
    };
    let name = structured_data_converter::to_mapped_item_name(this, item.id)?.ok_or(NULL)?;
    saved.put("id", Tag::String(name.as_str().into()));
    if this.backup_inconvertible_data && name.is_empty() {
        saved.put("VV|Id", Tag::Int(item.id));
    }
    saved.put("Count", Tag::Byte(item.amount as i8));
    let mut tag = Compound::new();
    write_to_tag(context, this, &mut item.components.clone(), &mut tag)?;
    saved.put("tag", Tag::Compound(tag));
    Ok(saved)
}

// Instead of: BlockItemPacketRewriter1_20_5.updateItemList/6 #e571172b
// Needs: BlockItemPacketRewriter1_20_5.itemFromTag/2
pub(crate) fn update_item_list(
    context: &mut Context<'_>,
    data: &mut Entries,
    tag: &Compound,
    key: &str,
    kind: &'static Component,
    _is_copied: bool,
) -> Result<(), Error> {
    let Some(all) = tag.list_of(key, TagKind::Compound) else { return Ok(()) };
    let mut items = Vec::new();
    for tag in all.tags().iter().take(256).filter_map(Tag::as_compound) {
        let item = rewriter::item_from_tag(context, &mut tag.clone())?;
        if !item.is_empty() {
            items.push(item);
        }
    }
    data.put_items(kind, items);
    Ok(())
}
