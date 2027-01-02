//! Block entities have new names since 1.11

use crate::chunk::old::chunk_1_9_3;
use crate::generated::v1_10_to_1_11::RULES;
use crate::generated::v1_10_to_1_11::block_entity_mappings1_11::to_new_identifier;
use crate::generated::v1_10_to_1_11::entity_mappings1_11::{to_client_spawner, to_server_item};
use crate::item::Item;
use crate::java::{self, NULL, Tags as _};
use crate::nbt::{List, Tag};
use crate::rewriter::item::backup_name;
use crate::types::{BLOCK_POSITION1_8, NAMED_COMPOUND_TAG, UNSIGNED_BYTE};
use crate::{Context, Error, Wrapper};

// Needs: BlockEntityMappings1_11.toNewIdentifier/1
// Needs: EntityMappings1_11.toClientSpawner/1
// Needs: EntityMappings1_11.toServerItem/1

// Instead of: Protocol1_10To1_11.registerPackets/0 LEVEL_CHUNK #a40117f3
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    for tag in &mut wrapper.passthrough(chunk_1_9_3(environment))?.block_entities {
        let tag = tag.as_mut().ok_or(NULL)?;
        let Some(id) = tag.text("id") else { continue };
        if id == "MobSpawner" {
            to_client_spawner(tag)?;
        }
        if let Some(name) = tag.text_tag_mut("id") {
            *name = to_new_identifier(&id)?.into();
        }
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_11.registerPackets/0 BLOCK_ENTITY_DATA #0c29442a
pub(crate) fn block_entity(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(BLOCK_POSITION1_8)?;
    let action = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let tag = wrapper.passthrough(NAMED_COMPOUND_TAG)?.as_mut();
    if action == 1
        && let Some(tag) = tag
    {
        to_client_spawner(tag)?;
    }
    let tag = wrapper.get_mut(NAMED_COMPOUND_TAG, 0)?.as_mut().ok_or(NULL)?;
    if let Some(id) = tag.text_tag_mut("id") {
        *id = to_new_identifier(&id.to_utf8())?.into();
    }
    Ok(())
}

// Instead of: ItemPacketRewriter1_11.handleItemToServer/2 #6ed6be37
pub(crate) fn item_to_server(_: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    if let Some(mut tag) = item.tag.take() {
        // Without the amount nothing may be left, and then Java forgets the tag
        let amount = tag.remove(RULES.backup_name()).filter(java::is_number);
        if let Some(amount) = &amount {
            item.amount = java::tag_to_byte(amount).into();
        }
        if amount.is_none() || !tag.is_empty() {
            if tag.remove(&backup_name(RULES, "clearEnch")).is_some() {
                tag.put("ench", Tag::List(List::default()));
            }
            item.tag = Some(tag);
        }
    }
    to_server_item(item)?;
    if matches!(item.id, 218..=234 | 449 | 450) {
        (item.id, item.data) = (1, 0);
    }
    Ok(())
}

/// Java forgets a hologram. There is none, as only `hologram-patch` makes them.
// Instead of: EntityTracker1_11.removeEntity/1 #6c78d722
pub(crate) fn before_remove(_: &mut Context<'_>, _: i32) -> Result<(), Error> {
    Ok(())
}
