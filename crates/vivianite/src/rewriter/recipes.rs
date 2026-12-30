//! The recipes themselves, which clients have got up to 1.21.1
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/RecipeRewriter.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_2to1_20_3/rewriter/RecipeRewriter1_20_3.java

use super::Rules;
use super::item::{to_client, types};
use super::item_packets::item;
use crate::item::Item;
use crate::java::NULL;
use crate::key::strip_minecraft_namespace;
use crate::protocol::Registry;
use crate::types::{BOOLEAN, FLOAT, STRING, VAR_INT};
use crate::{Context, Error, PacketType, Wrapper};

/// `RecipeRewriter1_20_3.register1_20_5`
pub(crate) fn register_1_20_5(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let serializers = rules.data().recipe_serializers.as_ref().ok_or(NULL)?;
        let size = *wrapper.passthrough(VAR_INT)?;
        let mut new_size = size;
        for _ in 0..size {
            let identifier = wrapper.read(STRING)?;
            let kind = wrapper.read(VAR_INT)?;
            if let Some(kind) = serializers.ids.get(kind) {
                wrapper.write(STRING, identifier);
                wrapper.write(VAR_INT, kind);
            } else {
                new_size -= 1;
                wrapper.set(VAR_INT, 0, new_size)?;
            }
            // Without a new kind the rest of it is still there, as in Java
            recipe(rules, wrapper, context, serializers.name(kind).ok_or(NULL)?, false)?;
        }
        Ok(())
    });
}

/// `handleRecipeType`. Old servers may have nothing in some places, which since 1.20.5 can't be (`RecipeRewriter1_20_5`).
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_3to1_20_5/rewriter/RecipeRewriter1_20_5.java
pub(crate) fn recipe(
    rules: Rules,
    wrapper: &mut Wrapper<'_>,
    context: &mut Context<'_>,
    kind: &str,
    may_be_nothing: bool,
) -> Result<(), Error> {
    let ingredients = |wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, count| {
        if may_be_nothing { real_ingredients(rules, wrapper, context, count) } else { ingredients(rules, wrapper, context, count) }
    };
    let result = |wrapper: &mut Wrapper<'_>, context: &mut Context<'_>| {
        if may_be_nothing { real_result(rules, wrapper, context) } else { item(rules, wrapper, context, false) }
    };
    match strip_minecraft_namespace(kind) {
        "crafting_shapeless" => {
            wrapper.passthrough(STRING)?; // Group
            wrapper.passthrough(VAR_INT)?; // Category in the book
            let count = *wrapper.passthrough(VAR_INT)?;
            ingredients(wrapper, context, count)?;
            result(wrapper, context)
        }
        "crafting_shaped" => {
            wrapper.passthrough(STRING)?; // Group
            wrapper.passthrough(VAR_INT)?; // Category in the book
            let width = *wrapper.passthrough(VAR_INT)?;
            let count = width.wrapping_mul(*wrapper.passthrough(VAR_INT)?);
            ingredients(wrapper, context, count)?;
            result(wrapper, context)?;
            wrapper.passthrough(BOOLEAN)?; // Shows a notification
            Ok(())
        }
        "smelting" | "blasting" | "smoking" | "campfire_cooking" => {
            wrapper.passthrough(STRING)?; // Group
            wrapper.passthrough(VAR_INT)?; // Category in the book
            ingredients(wrapper, context, 1)?;
            result(wrapper, context)?;
            wrapper.passthrough(FLOAT)?; // Experience
            wrapper.passthrough(VAR_INT)?; // Time
            Ok(())
        }
        "stonecutting" => {
            wrapper.passthrough(STRING)?; // Group
            ingredients(wrapper, context, 1)?;
            result(wrapper, context)
        }
        "smithing" => {
            ingredients(wrapper, context, 2)?;
            result(wrapper, context)
        }
        "smithing_transform" => {
            ingredients(wrapper, context, 3)?;
            result(wrapper, context)
        }
        "smithing_trim" => ingredients(wrapper, context, 3),
        "crafting_decorated_pot"
        | "crafting_special_armordye"
        | "crafting_special_bookcloning"
        | "crafting_special_mapcloning"
        | "crafting_special_mapextending"
        | "crafting_special_firework_rocket"
        | "crafting_special_firework_star"
        | "crafting_special_firework_star_fade"
        | "crafting_special_tippedarrow"
        | "crafting_special_bannerduplicate"
        | "crafting_special_shielddecoration"
        | "crafting_special_shulkerboxcoloring"
        | "crafting_special_suspiciousstew"
        | "crafting_special_repairitem" => {
            wrapper.passthrough(VAR_INT)?; // Category in the book
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `handleIngredient`, each a list of items that can stand for it
pub(crate) fn ingredients(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, count: i32) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    for _ in 0..count {
        let items: &mut Vec<Item> = wrapper.passthrough_and_map(&before.items, &after.items)?;
        items.iter_mut().try_for_each(|it| to_client(rules, context, it, false))?;
    }
    Ok(())
}

fn real_ingredients(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, count: i32) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    for _ in 0..count {
        let mut items = wrapper.read(&before.items)?;
        items.retain(|it| !it.is_empty());
        items.iter_mut().try_for_each(|it| to_client(rules, context, it, false))?;
        wrapper.write(&after.items, items);
    }
    Ok(())
}

fn real_result(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    let mut item = wrapper.read(&before.item)?;
    to_client(rules, context, &mut item, false)?;
    wrapper.write(&after.item, if item.is_empty() { Item::new(1, 1) } else { item });
    Ok(())
}
