//! The client only sends hashes of the items that it clicks on, and the server wants the items
//!
//! What the client gets of components is kept by its hash, and the items are put together from that again.

use crate::generated::api::tooltip_display;
use crate::generated::v1_21_4_to_1_21_5::RULES;
use crate::item::components::*;
use crate::item::hash::{self, Hashing};
use crate::item::hashed::{HASHED_ITEM, HashedItem};
use crate::item::shape::Shape;
use crate::item::{Component, Components, Content, Data, Entry, Item};
use crate::rewriter::item::{remove_foreign_backup, rewrite, to_server, types, update_ids};
use crate::types::{BYTE, SHORT, Type, VAR_INT};
use crate::version_types::TYPES_1_21_5;
use crate::{Context, Error, ErrorKind, Input, Wrapper};
use std::collections::HashMap;

/// One that the client has taken away and that doesn't exist. Java gives it to the server, but only the last one.
static NAMELESS: Component = Component { name: "", content: Content::Value(&Shape::VarInt), is_rewritable: false, is_hashable: false };

struct Kept {
    last_use: u64,
    /// Whether the tooltip of the item that had it first doesn't show it. Java has that in the component, whose bytes for the client
    /// don't say it any more, and so gives it back with the component to whatever item has it.
    is_hidden: bool,
    bytes: Box<[u8]>,
}

/// What a tooltip can show or not
const SHOWN: [&Component; 8] = [
    &DYED_COLOR1_21_5,
    &ATTRIBUTE_MODIFIERS1_21_5,
    &TRIM1_21_5,
    &ENCHANTMENTS1_21_5,
    &STORED_ENCHANTMENTS1_21_5,
    &CAN_PLACE_ON1_21_5,
    &CAN_BREAK1_21_5,
    &JUKEBOX_PLAYABLE1_21_5,
];

/// Components that the client has, as they are written, by their ids and hashes.
///
/// Java counts what its hash function has seen for its limits, here it is what is kept.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_21_4to1_21_5/storage/ItemHashStorage1_21_5.java
#[derive(Default)]
struct SentComponents {
    components: HashMap<(i32, i32), Kept>,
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

    fn put(&mut self, id: i32, hash: i32, is_hidden: bool, bytes: Vec<u8>) {
        self.uses += 1;
        if let Some(known) = self.components.get_mut(&(id, hash)) {
            known.last_use = self.uses;
            return;
        }
        self.weight += Self::weight(&bytes);
        self.components.insert((id, hash), Kept { last_use: self.uses, is_hidden, bytes: bytes.into() });
        while self.weight > Self::MAX_BYTES {
            let oldest = self.components.iter().min_by_key(|it| it.1.last_use).map(|it| *it.0);
            let Some(kept) = oldest.and_then(|it| self.components.remove(&it)) else { return };
            self.weight -= Self::weight(&kept.bytes);
        }
    }

    fn get(&mut self, id: i32, hash: i32) -> Option<&Kept> {
        self.uses += 1;
        let kept = self.components.get_mut(&(id, hash))?;
        kept.last_use = self.uses;
        if self.restored + kept.bytes.len() > Self::MAX_RESTORED {
            return None;
        }
        self.restored += kept.bytes.len();
        Some(kept)
    }
}

/// `trackStructuredData`
fn track(context: &mut Context<'_>, item: &Item) -> Result<(), Error> {
    let components: &Components = types(RULES)?.1.components;
    let tooltip = item.components.value(&TOOLTIP_DISPLAY1_21_5, tooltip_display::TYPE1_21_5)?;
    for entry in item.components.iter() {
        if matches!(entry.data, Data::Removed) || !hash::is_known(entry) {
            continue;
        }
        let hashing = Hashing { data: RULES.data(), is_mapped: true, components, synced: &context.world().registries };
        let hash = hash::component(entry, &hashing)?;
        let mut bytes = Vec::new();
        Item::write_entry(entry, &mut bytes, components, false)?;
        if hash != hash::UNKNOWN && bytes.len() <= SentComponents::MAX_COMPONENT {
            let is_hidden = SHOWN.iter().any(|it| std::ptr::eq(*it, entry.kind))
                && tooltip.as_ref().is_some_and(|it| it.hidden_components.contains(&entry.id));
            context.storage::<SentComponents>()?.put(entry.id, hash as i32, is_hidden, bytes);
        }
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_5.handleItemToClient/2 #d9774ed5
// Needs: BlockItemPacketRewriter1_21_5.backupHiddenAttributeModifiers/1
// Needs: BlockItemPacketRewriter1_21_5.updateItemData/1
// Needs: BlockItemPacketRewriter1_21_5.appendItemDataFixComponents/2
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, is_tracked: bool) -> Result<(), Error> {
    if item.is_empty() {
        return Ok(());
    }
    remove_foreign_backup(RULES, item)?;
    item.set_id(RULES.new_item(item.id).unwrap_or(-1))?;
    update_ids(RULES, item, true);
    crate::generated::v1_21_4_to_1_21_5::block_item_packet_rewriter1_21_5::backup_hidden_attribute_modifiers(item)?;
    rewrite(RULES, context, item, true)?;
    crate::generated::v1_21_4_to_1_21_5::block_item_packet_rewriter1_21_5::update_item_data(item)?;
    RULES.item_to_client(RULES, context, item)?;
    item.components.remove_unmapped();
    crate::generated::v1_21_4_to_1_21_5::block_item_packet_rewriter1_21_5::append_item_data_fix_components(context, item)?;
    if is_tracked { track(context, item) } else { Ok(()) }
}

/// `convertHashedItemToStructuredItem`: a component that isn't known is not there
fn item_of(context: &mut Context<'_>, hashed: &HashedItem) -> Result<Item, Error> {
    let components: &Components = types(RULES)?.1.components;
    let mut item = Item::new(hashed.id, hashed.amount);
    let sent = context.storage::<SentComponents>()?;
    let mut hidden = Vec::new();
    for (id, hash) in hashed.hashes() {
        if let Some(kept) = sent.get(*id, *hash) {
            if kept.is_hidden {
                hidden.push(*id);
            }
            item.components.put(Item::read_entry(&mut Input::new(&kept.bytes, Input::CLIENTBOUND_DEPTH), components, false)?);
        }
    }
    for &id in hashed.removed() {
        let kind = components.get(id).unwrap_or(&NAMELESS);
        item.components.put(Entry { kind, id, data: Data::Removed });
    }
    hide(&mut item, hidden, components)?;
    Ok(item)
}

/// Says it where [`to_server`] looks for it, which takes it away again
fn hide(item: &mut Item, hidden: Vec<i32>, components: &'static Components) -> Result<(), Error> {
    let tooltip = item.components.value(&TOOLTIP_DISPLAY1_21_5, tooltip_display::TYPE1_21_5)?;
    let mut tooltip = tooltip.map_or_else(|| tooltip_display::new(false, Default::default()), Ok)?;
    let mut has_changed = false;
    for id in hidden {
        has_changed |= tooltip.hidden_components.add(id)?;
    }
    if has_changed {
        let kind: &'static Component = &TOOLTIP_DISPLAY1_21_5;
        let id = components.iter().position(|it| it.is_some_and(|it| std::ptr::eq(it, kind))).ok_or(ErrorKind::Malformed("a component"))?;
        let mut bytes = Vec::new();
        tooltip_display::TYPE1_21_5.write(&mut bytes, &tooltip)?;
        item.components.put(Entry { kind, id: id as i32, data: Data::Bytes(bytes) });
    }
    Ok(())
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
            sent.put(1, hash, false, vec![0; 8]);
        }
        assert!(sent.get(1, 0).is_some());
        sent.put(1, 512, false, vec![0; SentComponents::MIN_WEIGHT * 2]);
        assert!(sent.get(1, 0).is_some() && sent.get(1, 1).is_none() && sent.get(1, 2).is_none() && sent.get(1, 3).is_some());
        assert!(sent.weight <= SentComponents::MAX_BYTES);

        sent.put(2, 0, false, vec![0; SentComponents::MAX_COMPONENT]);
        sent.restored = 0;
        assert_eq!((0..9).filter(|_| sent.get(2, 0).is_some()).count(), 8);
    }
}
