//! What 26.4 changed about items. The way back is the same in both steps.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/BlockItemPacketRewriter26_4.java

use super::max_damage::max_damage;
use crate::item::components::{
    CONSUMABLE26_3, CONSUMABLE26_4, DAMAGE, DISPENSE_BEHAVIOR, EQUIPPABLE1_21_6, EQUIPPABLE26_4, MAX_DAMAGE, TOOLTIP_DISPLAY1_21_5,
    TOOLTIP_DISPLAY26_4, UNBREAKABLE1_21_5,
};
use crate::item::hash;
use crate::item::hashed::HashedItem;
use crate::item::shape::fields;
use crate::item::{Component, Content, Data, Item, Items, Lookup};
use crate::nbt::{Compound, Tag};
use crate::rewriter::Rules;
use crate::rewriter::item::{self as items, number, number_data};
use crate::rewriter::nbt::is_key;
use crate::types::{Text, Type};
use crate::{Error, ErrorKind, Input};

/// A sound that is not one, which older versions need: itself, with its name and without a range
const EMPTY_SOUND: &[u8] = b"\x00\x1dminecraft:intentionally_empty\x00";
/// Lines are not split, the tooltip is shown, and nothing in it is hidden
const UNSPLIT: &[u8] = &[0, 0, 0];

const NOT_A_VALUE: ErrorKind = ErrorKind::Malformed("a component");

/// Whether these are the bytes of [EMPTY_SOUND], with any range
fn is_empty_sound(sound: &[u8]) -> Result<bool, Error> {
    match sound.split_first() {
        Some((0, direct)) => is_key(Some(&Text::MAX.read(&mut Input::new(direct, 0))?), "intentionally_empty"),
        _ => Ok(false),
    }
}

fn change_sounds(
    rules: Rules,
    item: &mut Item,
    from: &'static Component,
    to: &'static Component,
    ids: Lookup,
    change: fn(&[u8], &mut Vec<u8>) -> Result<(), Error>,
) -> Result<(), Error> {
    let components = items::types(rules)?.0.components;
    item.components.replace(from, to, ids, |data| {
        let (Data::Bytes(bytes), Content::Value(shape)) = (data, &from.content) else { return Err(NOT_A_VALUE.into()) };
        let mut new = Vec::with_capacity(bytes.len() + EMPTY_SOUND.len());
        for (name, value) in fields(shape, &bytes, components)? {
            if name.is_some_and(|it| it.ends_with("sound")) { change(value, &mut new)? } else { new.extend_from_slice(value) }
        }
        Ok(Data::Bytes(new))
    })
}

/// To 26.4: `upgradeData`
pub(in crate::protocols) fn upgrade(rules: Rules, item: &mut Item, ids: Lookup) -> Result<(), Error> {
    let change = |sound: &[u8], new: &mut Vec<u8>| {
        if is_empty_sound(sound)? {
            new.push(0);
        } else {
            new.push(1);
            new.extend_from_slice(sound);
        }
        Ok(())
    };
    change_sounds(rules, item, &CONSUMABLE26_3, &CONSUMABLE26_4, ids, change)?;
    change_sounds(rules, item, &EQUIPPABLE1_21_6, &EQUIPPABLE26_4, ids, change)?;
    if item.components.has(&TOOLTIP_DISPLAY26_4) {
        // It was given back from a backup, but it would come here from the older version
        return item.components.replace(&TOOLTIP_DISPLAY26_4, &TOOLTIP_DISPLAY26_4, ids, Ok);
    }
    item.components.replace(&TOOLTIP_DISPLAY1_21_5, &TOOLTIP_DISPLAY26_4, ids, |data| {
        let Data::Bytes(mut bytes) = data else { return Err(NOT_A_VALUE.into()) };
        bytes.insert(0, 1);
        Ok(Data::Bytes(bytes))
    })
}

/// To 26.3: `downgradeData`
pub(in crate::protocols) fn downgrade(rules: Rules, item: &mut Item, ids: Lookup) -> Result<(), Error> {
    item.components.remove(&DISPENSE_BEHAVIOR);
    item.components.replace(&TOOLTIP_DISPLAY26_4, &TOOLTIP_DISPLAY1_21_5, ids, |data| {
        let Data::Bytes(mut bytes) = data else { return Err(NOT_A_VALUE.into()) };
        bytes.drain(..1.min(bytes.len()));
        Ok(Data::Bytes(bytes))
    })?;
    let change = |sound: &[u8], new: &mut Vec<u8>| {
        new.extend_from_slice(match sound.split_first() {
            Some((1, sound)) => sound,
            _ => EMPTY_SOUND,
        });
        Ok(())
    };
    change_sounds(rules, item, &CONSUMABLE26_4, &CONSUMABLE26_3, ids, change)?;
    change_sounds(rules, item, &EQUIPPABLE26_4, &EQUIPPABLE1_21_6, ids, change)
}

pub(super) fn to_client(rules: Rules, item: &mut Item) -> Result<(), Error> {
    let ids = items::lookup(rules, true);
    upgrade(rules, item, ids)?;
    // Older versions never split lines
    if let Some(Data::Bytes(bytes)) = item.components.get_mut(&TOOLTIP_DISPLAY26_4) {
        bytes.first_mut().into_iter().for_each(|it| *it = 0);
    } else if !item.components.has(&TOOLTIP_DISPLAY26_4) {
        item.components.set(&TOOLTIP_DISPLAY26_4, Data::Bytes(UNSPLIT.into()), ids);
    }
    for entry in item.components.iter_mut() {
        // Java looks for items and arrays of them, and what decorates a pot is a class of its own
        if matches!(entry.kind.content, Content::Items(Items::Sides(_))) {
            continue;
        }
        if let Data::Items(nested) = &mut entry.data {
            nested.iter_mut().flatten().try_for_each(|it| limit_damage(rules, it))?;
        }
    }
    items::data_to_client(rules, item)
}

/// `handleInvalidDamage`: 26.4 doesn't accept items in items that are broken
fn limit_damage(rules: Rules, item: &mut Item) -> Result<(), Error> {
    if item.is_empty() {
        return Ok(());
    }
    let Some(damage) = number(item, &DAMAGE)? else { return Ok(()) };
    if item.components.get(&UNBREAKABLE1_21_5).is_some() {
        return Ok(());
    }
    let max = number(item, &MAX_DAMAGE)?.unwrap_or_else(|| max_damage(item.id));
    if max > 0 && damage >= max {
        items::save(rules, item, "damage", Tag::Int(damage))?;
        item.components.set(&DAMAGE, number_data(max - 1), items::lookup(rules, true));
    }
    Ok(())
}

pub(super) fn to_server(rules: Rules, item: &mut Item) -> Result<(), Error> {
    if item.components.bytes(&TOOLTIP_DISPLAY26_4) == Some(UNSPLIT) {
        item.components.remove(&TOOLTIP_DISPLAY26_4);
    }
    downgrade(rules, item, items::lookup(rules, false))?;
    items::data_to_server(rules, item)
}

pub(super) fn restore(rules: Rules, item: &mut Item, custom: &mut Compound) {
    if let Some(damage) = items::take(rules, custom, "damage").and_then(|it| it.as_i32()) {
        item.components.set(&DAMAGE, number_data(damage), items::lookup(rules, false));
    }
}

/// The client doesn't say that lines are not split if the server hasn't said it either
pub(super) fn handle_hashed(rules: &'static crate::data::StepData, item: &mut HashedItem) {
    let id = rules.data_components.as_ref().and_then(|it| it.mapped_id("tooltip_display"));
    let unsplit = hash::map(vec![(hash::text(&["split_lines"]), hash::boolean(false))]) as i32;
    if let Some(id) = id.filter(|it| item.hash(*it) == Some(unsplit)) {
        item.remove_hash(id);
    }
}
