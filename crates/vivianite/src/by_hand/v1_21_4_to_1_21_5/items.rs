//! The client only sends hashes of the items that it clicks on, and the server wants the items
//!
//! What the client gets of components is kept by its hash, and the items are put together from that again.

use crate::generated::v1_21_4_to_1_21_5::RULES;
use crate::item::hash::{self, Hashing};
use crate::item::hashed::{HASHED_ITEM, HashedItem};
use crate::item::{Components, Data, Entry, Item};
use crate::rewriter::item::{remove_foreign_backup, rewrite, to_server, types, update_ids};
use crate::types::{BYTE, SHORT, VAR_INT};
use crate::version_types::TYPES_1_21_5;
use crate::{Context, Error, ErrorKind, Input, Wrapper};
use std::collections::HashMap;

/// Components that the client has, as they are written, by their ids and hashes.
///
/// Java counts what its hash function has seen for its limits, here it is what is kept.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_21_4to1_21_5/storage/ItemHashStorage1_21_5.java
#[derive(Default)]
struct SentComponents {
    components: HashMap<(i32, i32), (u64, Box<[u8]>)>,
    /// Counts every use, to forget what was not used for the longest time
    uses: u64,
    weight: usize,
    restored: usize,
}

impl SentComponents {
    const MAX_BYTES: usize = 8 << 20;
    const MIN_WEIGHT: usize = Self::MAX_BYTES / 512;
    const MAX_COMPONENT: usize = 1 << 20;
    /// For one packet: a hash is far shorter than what it stands for
    const MAX_RESTORED: usize = 8 << 20;

    fn weight(bytes: &[u8]) -> usize {
        bytes.len().max(Self::MIN_WEIGHT)
    }

    fn put(&mut self, id: i32, hash: i32, bytes: Vec<u8>) {
        self.uses += 1;
        if let Some(known) = self.components.get_mut(&(id, hash)) {
            known.0 = self.uses;
            return;
        }
        self.weight += Self::weight(&bytes);
        self.components.insert((id, hash), (self.uses, bytes.into()));
        while self.weight > Self::MAX_BYTES {
            let oldest = self.components.iter().min_by_key(|it| it.1.0).map(|it| *it.0);
            let Some((_, bytes)) = oldest.and_then(|it| self.components.remove(&it)) else { return };
            self.weight -= Self::weight(&bytes);
        }
    }

    fn get(&mut self, id: i32, hash: i32) -> Option<&[u8]> {
        self.uses += 1;
        let (last_use, bytes) = self.components.get_mut(&(id, hash))?;
        *last_use = self.uses;
        if self.restored + bytes.len() > Self::MAX_RESTORED {
            return None;
        }
        self.restored += bytes.len();
        Some(bytes)
    }
}

/// `trackStructuredData`
fn track(context: &mut Context<'_>, item: &Item) -> Result<(), Error> {
    let components: &Components = types(RULES)?.1.components;
    for entry in item.components.iter() {
        if matches!(entry.data, Data::Removed) || !hash::is_known(entry) {
            continue;
        }
        let hashing = Hashing { data: RULES.data(), is_mapped: true, components, synced: &context.world().registries };
        let hash = hash::component(entry, &hashing)?;
        let mut bytes = Vec::new();
        Item::write_entry(entry, &mut bytes, components, false)?;
        if hash != hash::UNKNOWN && bytes.len() <= SentComponents::MAX_COMPONENT {
            context.storage::<SentComponents>()?.put(entry.id, hash as i32, bytes);
        }
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_5.handleItemToClient/2 #b6cee164
// Needs: BlockItemPacketRewriter1_21_5.backupHiddenAttributeModifiers/1
// Needs: BlockItemPacketRewriter1_21_5.updateItemData/1
// Needs: BlockItemPacketRewriter1_21_5.appendItemDataFixComponents/2
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, is_tracked: bool) -> Result<(), Error> {
    remove_foreign_backup(RULES, item)?;
    item.set_id(RULES.new_item(item.id).unwrap_or(-1))?;
    update_ids(RULES, item, true);
    crate::generated::v1_21_4_to_1_21_5::block_item_packet_rewriter1_21_5::backup_hidden_attribute_modifiers(item)?;
    rewrite(RULES, context, item, true)?;
    crate::generated::v1_21_4_to_1_21_5::block_item_packet_rewriter1_21_5::update_item_data(item)?;
    RULES.item_to_client(RULES, context, item)?;
    crate::generated::v1_21_4_to_1_21_5::block_item_packet_rewriter1_21_5::append_item_data_fix_components(context, item)?;
    if is_tracked { track(context, item) } else { Ok(()) }
}

/// `convertHashedItemToStructuredItem`: a component that isn't known is not there
fn item_of(context: &mut Context<'_>, hashed: &HashedItem) -> Result<Item, Error> {
    let components: &Components = types(RULES)?.1.components;
    let mut item = Item::new(hashed.id, hashed.amount);
    let sent = context.storage::<SentComponents>()?;
    for (id, hash) in hashed.hashes() {
        if let Some(bytes) = sent.get(*id, *hash) {
            let mut input = Input::new(bytes, Input::CLIENTBOUND_DEPTH);
            input.is_copy = true;
            item.components.put(Item::read_entry(&mut input, components, false)?);
        }
    }
    for &id in hashed.removed() {
        item.components.put(Entry { kind: components.get(id)?, id, data: Data::Removed });
    }
    Ok(item)
}

fn restore(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let hashed = wrapper.read(HASHED_ITEM)?;
    let mut item = item_of(context, &hashed)?;
    to_server(RULES, context, &mut item)?;
    wrapper.write(&TYPES_1_21_5.item, item);
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_5.registerPackets/0 CONTAINER_CLICK #6f8b9da7
pub(crate) fn handle_click(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(VAR_INT)?; // Container
    wrapper.passthrough(VAR_INT)?; // State
    wrapper.passthrough(SHORT)?; // Slot
    wrapper.passthrough(BYTE)?; // Button
    wrapper.passthrough(VAR_INT)?; // Mode
    context.storage::<SentComponents>()?.restored = 0;
    let changed = *wrapper.passthrough(VAR_INT)?;
    if changed > 128 {
        return Err(ErrorKind::Limit("the slots that changed").into());
    }
    for _ in 0..changed {
        wrapper.passthrough(SHORT)?; // Slot
        restore(wrapper, context)?;
    }
    restore(wrapper, context) // On the cursor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_have_limits() {
        let mut sent = SentComponents::default();
        for hash in 0..512 {
            sent.put(1, hash, vec![0; 8]);
        }
        assert!(sent.get(1, 0).is_some());
        sent.put(1, 512, vec![0; SentComponents::MIN_WEIGHT * 2]);
        assert!(sent.get(1, 0).is_some() && sent.get(1, 1).is_none() && sent.get(1, 2).is_none() && sent.get(1, 3).is_some());
        assert!(sent.weight <= SentComponents::MAX_BYTES);

        sent.put(2, 0, vec![0; SentComponents::MAX_COMPONENT]);
        sent.restored = 0;
        assert_eq!((0..9).filter(|_| sent.get(2, 0).is_some()).count(), 8);
    }
}
