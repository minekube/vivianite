//! The packets that have items in them
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/ItemRewriter.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/StructuredItemRewriter.java

use super::item::{hashed_to_server, to_client, to_server, types};
use super::nbt::MISSING;
use super::{Rules, changes, changes_ids, registry, text};
use crate::generated::api::item_rewriter::should_ignore1_20_5_click_items;
use crate::item::Item;
use crate::item::hashed::HASHED_ITEM;
use crate::item::rewrite::Rewriting;
use crate::protocol::Registry;
use crate::types::{
    BOOLEAN, BYTE, FLOAT, Holder, INT, Named, OPTIONAL_STRING, SHORT, STRING, STRING_ARRAY, TRUSTED_COMPOUND_TAG,
    TRUSTED_COMPOUND_TAG_HOLDER, Type, UNSIGNED_BYTE, VAR_INT,
};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};

/// `passthroughClientboundItem`
pub(crate) fn item(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, is_tracked: bool) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    let mut item = wrapper.read(&before.item)?;
    to_client(rules, context, &mut item, is_tracked)?;
    wrapper.write(&after.item, item);
    Ok(())
}

/// `passthroughClientboundItemTemplate`
pub(crate) fn template(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    let mut item = wrapper.read(&before.template)?;
    to_client(rules, context, &mut item, false)?;
    wrapper.write(&after.template, item);
    Ok(())
}

fn hashed_item(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    hashed_to_server(rules, context, wrapper.passthrough(HASHED_ITEM)?)
}

pub(crate) fn register_set_content_1_17_1(registry: &mut Registry, rules: Rules, packet: PacketType) {
    set_content(registry, rules, packet, UNSIGNED_BYTE);
}

pub(crate) fn register_set_content_1_21_2(registry: &mut Registry, rules: Rules, packet: PacketType) {
    set_content(registry, rules, packet, VAR_INT);
}

fn set_content<T: Type>(registry: &mut Registry, rules: Rules, packet: PacketType, container: &'static Named<T>) {
    registry.register(packet, move |wrapper, context| {
        let (before, after) = types(rules)?;
        wrapper.passthrough(container)?;
        wrapper.passthrough(VAR_INT)?; // State
        let items: &mut Vec<Item> = wrapper.passthrough_and_map(&before.items, &after.items)?;
        items.iter_mut().try_for_each(|it| to_client(rules, context, it, true))?;
        item(rules, wrapper, context, true)
    });
}

pub(crate) fn register_set_slot_1_21_2(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Container
        wrapper.passthrough(VAR_INT)?; // State
        wrapper.passthrough(SHORT)?; // Slot
        item(rules, wrapper, context, true)
    });
}

/// What a container shows besides its items: for a table for enchantments also what it could give
pub(crate) fn register_container_set_data(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().enchantments) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(UNSIGNED_BYTE)?; // Container
        if (4..=6).contains(wrapper.passthrough(SHORT)?) {
            let enchantment = wrapper.passthrough(SHORT)?;
            let ids = rules.data().enchantments.as_ref();
            *enchantment = ids.and_then(|it| it.ids.get(i32::from(*enchantment))).unwrap_or(-1) as i16;
        }
        Ok(())
    });
}

pub(crate) fn register_open_screen(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !rules.has_texts() && !changes_ids(&rules.data().menus) {
        return;
    }
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Container
        let kind = wrapper.read(VAR_INT)?;
        let kind = rules.data().menus.as_ref().map_or(Some(kind), |it| it.ids.get(kind));
        let Some(kind) = kind else {
            wrapper.cancel();
            return Ok(());
        };
        wrapper.write(VAR_INT, kind);
        if rules.has_texts() { text::passthrough(rules, wrapper, context) } else { Ok(()) }
    });
}

pub(crate) fn register_set_equipment(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Entity
        loop {
            // The highest bit says that more follow
            let slot = *wrapper.passthrough(BYTE)?;
            item(rules, wrapper, context, false)?;
            if slot >= 0 {
                return Ok(());
            }
        }
    });
}

pub(crate) fn register_set_creative_mode_slot_1_21_5(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        if !context.world().insta_build {
            wrapper.cancel();
            return Ok(());
        }
        let (before, after) = types(rules)?;
        wrapper.passthrough(SHORT)?; // Slot
        let mut item = wrapper.read(&after.length_prefixed)?;
        to_server(rules, context, &mut item)?;
        wrapper.write(&before.length_prefixed, item);
        Ok(())
    });
}

/// `registerContainerClick1_17_1`, which can throw the items away before anything of them is read
pub(crate) fn register_container_click<T: Type>(registry: &mut Registry, rules: Rules, packet: PacketType, container: &'static Named<T>) {
    registry.register(packet, move |wrapper, context| {
        let (before, after) = types(rules)?;
        wrapper.passthrough(container)?;
        if should_ignore1_20_5_click_items(context)? {
            wrapper.read(VAR_INT)?;
            wrapper.write(VAR_INT, -1); // No state, so the server sends the whole container again
            wrapper.passthrough(SHORT)?; // Slot
            wrapper.passthrough(BYTE)?; // Button
            wrapper.passthrough(VAR_INT)?; // Mode
            wrapper.clear_input();
            wrapper.write(VAR_INT, 0); // Slots that changed
            wrapper.write(&before.item, if before.item.0.tag().is_some() { Item::hole() } else { Item::default() });
            return Ok(());
        }
        wrapper.passthrough(VAR_INT)?; // State
        wrapper.passthrough(SHORT)?; // Slot
        wrapper.passthrough(BYTE)?; // Button
        wrapper.passthrough(VAR_INT)?; // Mode
        let mut item = |wrapper: &mut Wrapper<'_>| -> Result<(), Error> {
            let mut item = wrapper.read(&after.item)?;
            to_server(rules, context, &mut item)?;
            wrapper.write(&before.item, item);
            Ok(())
        };
        let changed = *wrapper.passthrough(VAR_INT)?;
        if changed > 128 {
            return Err(ErrorKind::Limit("the slots that changed").into());
        }
        for _ in 0..changed {
            wrapper.passthrough(SHORT)?; // Slot
            item(wrapper)?;
        }
        item(wrapper) // On the cursor
    });
}

pub(crate) fn register_container_click_1_21_5(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Container
        wrapper.passthrough(VAR_INT)?; // State
        wrapper.passthrough(SHORT)?; // Slot
        wrapper.passthrough(BYTE)?; // Button
        wrapper.passthrough(VAR_INT)?; // Mode
        let changed = *wrapper.passthrough(VAR_INT)?;
        if changed > 128 {
            return Err(ErrorKind::Limit("the slots that changed").into());
        }
        for _ in 0..changed {
            wrapper.passthrough(SHORT)?; // Slot
            hashed_item(rules, wrapper, context)?;
        }
        hashed_item(rules, wrapper, context) // On the cursor
    });
}

pub(crate) fn register_set_player_inventory(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Slot
        item(rules, wrapper, context, true)
    });
}

pub(crate) fn register_set_cursor_item(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| item(rules, wrapper, context, true));
}

pub(crate) fn register_cooldown(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().items) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        let id = wrapper.passthrough(VAR_INT)?;
        *id = rules.new_item(*id).unwrap_or(-1);
        Ok(())
    });
}

pub(crate) fn register_cooldown_1_21_2(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes(&rules.data().items) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        // A group, which often is the name of the item
        let group = wrapper.passthrough(STRING)?;
        if let Some(new) = (Rewriting { rules, to_client: true }).item_name(group) {
            *group = super::full_name(new.ok_or(MISSING)?);
        }
        Ok(())
    });
}

pub(crate) fn register_merchant_offers_1_20_5(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let (before, after) = types(rules)?;
        wrapper.passthrough(VAR_INT)?; // Container
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            let mut price = wrapper.read(&before.cost)?;
            to_client(rules, context, &mut price, true)?;
            wrapper.write(&after.cost, price);
            item(rules, wrapper, context, false)?; // What is sold
            let mut second = wrapper.read(&before.optional_cost)?;
            second.iter_mut().try_for_each(|it| to_client(rules, context, it, true))?;
            wrapper.write(&after.optional_cost, second);
            wrapper.passthrough(BOOLEAN)?; // Out of stock
            wrapper.passthrough(INT)?; // How often it was bought
            wrapper.passthrough(INT)?; // How often it can be
            wrapper.passthrough(INT)?; // Experience
            wrapper.passthrough(INT)?; // Special price
            wrapper.passthrough(FLOAT)?; // How much the price changes
            wrapper.passthrough(INT)?; // Demand
        }
        Ok(())
    });
}

/// `registerAdvancements1_20_3`, where the place stands behind what is shown, and `registerAdvancements26_3`
pub(crate) fn register_advancements(registry: &mut Registry, rules: Rules, packet: PacketType, has_place_in_display: bool) {
    let place = |wrapper: &mut Wrapper<'_>| -> Result<(), Error> {
        wrapper.passthrough(FLOAT)?; // X
        wrapper.passthrough(FLOAT)?; // Y
        Ok(())
    };
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(BOOLEAN)?; // Forget all others
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            wrapper.passthrough(STRING)?; // Name
            wrapper.passthrough(OPTIONAL_STRING)?; // Parent
            if *wrapper.passthrough(BOOLEAN)? {
                advancement_display(rules, wrapper, context)?;
                if has_place_in_display {
                    place(wrapper)?;
                }
            }
            for _ in 0..*wrapper.passthrough(VAR_INT)? {
                wrapper.passthrough(STRING_ARRAY)?; // Requirements
            }
            wrapper.passthrough(BOOLEAN)?; // Send telemetry
            if !has_place_in_display {
                place(wrapper)?;
            }
        }
        Ok(())
    });
}

/// `passthroughAdvancementDisplayData`
fn advancement_display(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    text::passthrough(rules, wrapper, context)?; // Title
    text::passthrough(rules, wrapper, context)?; // Description
    template(rules, wrapper, context)?; // Icon
    wrapper.passthrough(VAR_INT)?; // Frame
    if *wrapper.passthrough(INT)? & 1 != 0 {
        wrapper.passthrough(STRING)?; // Background
    }
    Ok(())
}

pub(crate) fn register_show_dialog(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| match wrapper.passthrough(TRUSTED_COMPOUND_TAG_HOLDER)? {
        Holder::Id(_) => Ok(()),
        Holder::Direct(dialog) => registry::update_dialog(rules, context, dialog.as_mut().ok_or(MISSING)?),
    });
}

pub(crate) fn register_show_dialog_direct(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        registry::update_dialog(rules, context, wrapper.passthrough(TRUSTED_COMPOUND_TAG)?.as_mut().ok_or(MISSING)?)
    });
}
