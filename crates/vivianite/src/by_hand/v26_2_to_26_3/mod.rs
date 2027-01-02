//! What 26.3 has made of items, tags and the conditions of enchantments

use crate::generated::v26_2_to_26_3::RULES;
use crate::generated::v26_2_to_26_3::protocol_storables26_3::ProtocolStorables26_3;
use crate::item::components::{
    CONSUMABLE1_21_11, CONSUMABLE26_3, DEATH_PROTECTION1_21_2, DEATH_PROTECTION26_3, POT_DECORATIONS1_20_5, POT_DECORATIONS26_3,
    change_teleports,
};
use crate::item::{Component, Data, Entries, Item};
use crate::java;
use crate::nbt::{Compound, Tag};
use crate::rewriter::nbt::{compound, compounds, is_key};
use crate::rewriter::registry::handle_term;
use crate::rewriter::tag::{RegistryType, handle, handle_with};
use crate::types::{Type, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, ErrorKind, Input, Wrapper};

// Items

/// Which effects of a component of 26.2 already have what only 26.3 knows. It is there between `restoreBackupData` and `upgradeData`, where
/// Java has effects of 26.3 in a component of 26.2.
pub(crate) static DIRECTIONAL_WHEN_USED: Component = Component { ..DIRECTIONAL };
pub(crate) static DIRECTIONAL_WHEN_SAVED: Component = Component { ..DIRECTIONAL };
const DIRECTIONAL: Component = Component {
    name: "",
    content: crate::item::Content::Value(&crate::item::shape::Shape::Nothing),
    is_rewritable: false,
    is_hashable: false,
};

// Instead of: BlockItemPacketRewriter26_3.upgradeData/1 CONSUMABLE1_21_11 #876edcfe
pub(crate) fn upgrade_consumable(entries: &mut Entries) -> Result<(), Error> {
    upgrade_effects(entries, &CONSUMABLE1_21_11, &CONSUMABLE26_3, &DIRECTIONAL_WHEN_USED)
}

// Instead of: BlockItemPacketRewriter26_3.upgradeData/1 DEATH_PROTECTION1_21_2 #c269a741
pub(crate) fn upgrade_death_protection(entries: &mut Entries) -> Result<(), Error> {
    upgrade_effects(entries, &DEATH_PROTECTION1_21_2, &DEATH_PROTECTION26_3, &DIRECTIONAL_WHEN_SAVED)
}

fn upgrade_effects(
    entries: &mut Entries,
    from: &'static Component,
    to: &'static Component,
    directional: &'static Component,
) -> Result<(), Error> {
    let directional = if let Some(Data::Places(places)) = entries.remove(directional) { places } else { Vec::new() };
    change_effects(entries, from, to, |place, value, output| {
        output.extend_from_slice(value);
        output.push(directional.contains(&place).into());
    })
}

// Instead of: BlockItemPacketRewriter26_3.downgradeData/1 CONSUMABLE26_3 #1eb8afcb
pub(crate) fn downgrade_consumable(entries: &mut Entries) -> Result<(), Error> {
    change_effects(entries, &CONSUMABLE26_3, &CONSUMABLE1_21_11, |_, value, output| output.extend(value.iter().take(4)))
}

// Instead of: BlockItemPacketRewriter26_3.downgradeData/1 DEATH_PROTECTION26_3 #9d630638
pub(crate) fn downgrade_death_protection(entries: &mut Entries) -> Result<(), Error> {
    change_effects(entries, &DEATH_PROTECTION26_3, &DEATH_PROTECTION1_21_2, |_, value, output| output.extend(value.iter().take(4)))
}

fn change_effects(
    entries: &mut Entries,
    from: &'static Component,
    to: &'static Component,
    change: impl FnMut(i32, &[u8], &mut Vec<u8>),
) -> Result<(), Error> {
    let ids = entries.lookup();
    entries.replace(from, to, ids, |data| match data {
        Data::Bytes(bytes) => change_teleports(from, &bytes, change).map(Data::Bytes),
        data => Ok(data),
    })
}

/// Templates can't be air, sides that aren't there are bricks
// Instead of: BlockItemPacketRewriter26_3.upgradeData/1 POT_DECORATIONS1_20_5 #b77a3b2d
pub(crate) fn upgrade_pot(entries: &mut Entries) -> Result<(), Error> {
    let ids = entries.lookup();
    entries.replace(&POT_DECORATIONS1_20_5, &POT_DECORATIONS26_3, ids, |data| {
        let Data::Bytes(bytes) = data else { return Ok(data) };
        let items = VAR_INT_ARRAY_PRIMITIVE.read(&mut Input::new(&bytes, Input::CLIENTBOUND_DEPTH))?;
        Ok(Data::Items((0..4).map(|side| items.get(side).filter(|it| **it > 0).map(|it| Item::template(*it, 1))).collect()))
    })
}

// Instead of: BlockItemPacketRewriter26_3.downgradeData/1 POT_DECORATIONS1_20_5 #4aecac3d
pub(crate) fn downgrade_pot(entries: &mut Entries) -> Result<(), Error> {
    let brick = RULES.data().items.as_ref().and_then(|it| it.id("brick")).unwrap_or(-1);
    let ids = entries.lookup();
    entries.replace(&POT_DECORATIONS26_3, &POT_DECORATIONS1_20_5, ids, |data| {
        let Data::Items(items) = data else { return Ok(data) };
        let mut bytes = Vec::new();
        VAR_INT_ARRAY_PRIMITIVE.write(&mut bytes, &items.iter().map(|it| it.as_ref().map_or(brick, |it| it.id)).collect())?;
        Ok(Data::Bytes(bytes))
    })
}

// The ids of names

// Instead of: MappingData26_3.itemIds/1 #79397630
pub(crate) fn item_ids(names: &[&str]) -> Result<Vec<i32>, Error> {
    let items = RULES.data().items.as_ref().ok_or(ErrorKind::Malformed("the items of a step"))?;
    Ok(names.iter().filter_map(|it| items.mapped_id(it)).collect())
}

// Tags

/// Tags that nobody knows never fit before 26.3, so those that enchantments ask for and the server doesn't send are empty
// Instead of: Protocol26_2To26_3.At113.handle/2 #ffd0c764
pub(crate) fn handle_tags(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, of: RegistryType) -> Result<(), Error> {
    if of != RegistryType::DamageType {
        return handle(RULES, wrapper, Some(of));
    }
    let referenced = &context.storage::<ProtocolStorables26_3>()?.referenced_damage_type_tags;
    let referenced = referenced.in_order()?.cloned().collect::<Vec<_>>();
    handle_with(RULES, wrapper, Some(of), &referenced)
}

// Enchantments

const MISSING: ErrorKind = ErrorKind::Malformed("the condition of an enchantment");

/// In Java `condition` is the same object as the `type` of the term, so what is done with one of them is done with both
// Needs: RegistryDataRewriter26_3.toIntProvider/1
// Needs: RegistryDataRewriter26_3.toFloatProvider/1
// Needs: RegistryDataRewriter26_3.updateIntRange/1
// Instead of: RegistryDataRewriter26_3.updateEnchantmentTerm/1 #36d162d1
pub(crate) fn update_enchantment_term(term: &mut Compound) -> Result<(), Error> {
    let Some(condition) = term.remove("condition").map(java::string_from).transpose()? else { return handle_term(RULES, term) };
    let condition = condition.to_utf8().into_owned();
    term.put("type", Tag::String(condition.as_str().into()));
    update_number_providers(term, &condition)?;
    if is_key(Some(&condition), "damage_source_properties")?
        && let Some(tags) = compound(term, "predicate").and_then(|it| compounds(it, "tags"))
    {
        for tag in tags {
            let Some(Tag::String(name)) = tag.get_mut("id") else { return Err(MISSING.into()) };
            *name = format!("#{}", name.to_utf8()).into();
        }
    }
    handle_term(RULES, term)?;
    // After the other one, which looks for the block under its old name
    if is_key(Some(&condition), "block_state_property")? {
        if let Some(it) = term.get_mut("type") {
            *it = Tag::String("minecraft:match_block".into());
        }
        let blocks = term.remove("block").ok_or(MISSING)?;
        term.put("blocks", blocks);
        if let Some(properties) = term.remove("properties") {
            term.put("state", properties);
        }
    }
    Ok(())
}

/// Numbers are asked for as whole ones or as others now
fn update_number_providers(term: &mut Compound, condition: &str) -> Result<(), Error> {
    let to_int = crate::generated::v26_2_to_26_3::registry_data_rewriter26_3::to_int_provider;
    let to_float = crate::generated::v26_2_to_26_3::registry_data_rewriter26_3::to_float_provider;
    let int_range = |mut it| crate::generated::v26_2_to_26_3::registry_data_rewriter26_3::update_int_range(&mut it).map(|()| it);
    let convert = |term: &mut Compound, from, to, change: fn(Tag) -> Result<Tag, Error>| -> Result<(), Error> {
        if let Some(value) = term.remove(from) {
            term.put(to, change(value)?);
        }
        Ok(())
    };
    if is_key(Some(condition), "value_check")? {
        term.put("type", Tag::String("int_value_check".into()));
        convert(term, "value", "value", to_int)?;
        convert(term, "range", "test", int_range)?;
    } else if is_key(Some(condition), "time_check")? {
        convert(term, "value", "value", int_range)?;
    } else if is_key(Some(condition), "random_chance")? {
        convert(term, "chance", "chance", to_float)?;
    }
    Ok(())
}
