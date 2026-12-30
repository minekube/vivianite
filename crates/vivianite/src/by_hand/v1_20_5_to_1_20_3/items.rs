use crate::by_hand::v1_20_3_to_1_20_5::items::to_old_item;
use crate::generated::v1_20_3_to_1_20_5::block_item_packet_rewriter1_20_5 as vv;
use crate::generated::v1_20_3_to_1_20_5::structured_data_converter::StructuredDataConverter;
use crate::generated::v1_20_5_to_1_20_3::RULES;
use crate::item::components::{CUSTOM_DATA, FIREWORKS};
use crate::item::{Data, Item};
use crate::nbt::{Compound, Tag};
use crate::rewriter::{enchantments, item};
use crate::{Context, Error, ProtocolVersion};

const HASHES: &str = "VV|original_hashes";
const FIREWORK_ROCKET: i32 = 1105;

// Instead of: BlockItemPacketRewriter1_20_5.handleItemToClient/2 #530caa84
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, is_tracked: bool) -> Result<(), Error> {
    if item.is_empty() {
        *item = Item::hole();
        return Ok(());
    }
    let ids = item::lookup(RULES, true);
    item.components.set_lookup(ids);
    enchantments::hide_unknown(RULES, item)?;
    item::base_to_client(RULES, context, item, is_tracked)?;
    item::texts_to_client(RULES, context, item)?;
    // Its default isn't written by servers with 1.20.6
    if item.id == FIREWORK_ROCKET && !item.components.has(&FIREWORKS) {
        item.components.set(&FIREWORKS, Data::Bytes(vec![1, 0]), ids);
    }
    // What the conversion adds can't be told from it later
    let custom = item.components.compound(&CUSTOM_DATA)?.cloned();
    to_old_item(context, item, &StructuredDataConverter { backup_inconvertible_data: true })?;
    match custom {
        Some(custom) => {
            item.tag.get_or_insert_default().put(RULES.backup_name(), Tag::Compound(custom));
        }
        None => item.tag = item.tag.take().filter(|it| !it.is_empty()),
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_20_5.handleItemToServer/2 #2da9dc02
pub(crate) fn to_server(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        *item = Item::default();
        return Ok(());
    }
    let stripped = check_stored_hash(context, item);
    let mut new = vv::to_structured_item_2(context, item, false)?;
    let custom = match item.tag.as_mut().and_then(|it| it.remove(RULES.backup_name())) {
        Some(Tag::Compound(custom)) => Some(custom),
        _ => None,
    };
    new.components.set_lookup(item::lookup(RULES, false));
    if let Some(custom) = stripped.or(custom) {
        new.components.put_compound(&CUSTOM_DATA, custom);
    }
    *item = new;
    enchantments::to_server(RULES, item)?;
    item::base_to_server(RULES, context, item)
}

/// The server needs nothing but the amount, the id and the hashes of an item that a player can't make up
// Instead of: BlockItemPacketRewriter1_20_5.checkStoredHash/2 #01ceb84b
pub(crate) fn check_stored_hash(context: &mut Context<'_>, item: &mut Item) -> Option<Compound> {
    if context.route().server() < ProtocolVersion::V1_21_5 || context.world().insta_build {
        return None;
    }
    let hashes = item.tag.as_mut()?.remove(HASHES);
    item.tag = None;
    let Some(hashes @ Tag::Compound(_)) = hashes else { return None };
    let mut stripped = Compound::new();
    stripped.put(HASHES, hashes);
    item.tag = Some(stripped.clone());
    Some(stripped)
}
