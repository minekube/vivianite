//! The recipes themselves, which clients have got up to 1.21.1
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/RecipeRewriter.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_2to1_20_3/rewriter/RecipeRewriter1_20_3.java

use super::Rules;
use super::item::{to_client, types};
use super::item_packets::item;
use crate::item::Item;
use crate::java::NULL;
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
            recipe(rules, wrapper, context, serializers.name(kind).ok_or(NULL)?)?;
        }
        Ok(())
    });
}

/// `handleRecipeType`
fn recipe(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, kind: &str) -> Result<(), Error> {
    match kind {
        "crafting_shapeless" => {
            wrapper.passthrough(STRING)?; // Group
            wrapper.passthrough(VAR_INT)?; // Category in the book
            let count = *wrapper.passthrough(VAR_INT)?;
            ingredients(rules, wrapper, context, count)?;
            item(rules, wrapper, context, false)
        }
        "crafting_shaped" => {
            wrapper.passthrough(STRING)?; // Group
            wrapper.passthrough(VAR_INT)?; // Category in the book
            let width = *wrapper.passthrough(VAR_INT)?;
            let count = width.wrapping_mul(*wrapper.passthrough(VAR_INT)?);
            ingredients(rules, wrapper, context, count)?;
            item(rules, wrapper, context, false)?;
            wrapper.passthrough(BOOLEAN)?; // Shows a notification
            Ok(())
        }
        "smelting" | "blasting" | "smoking" | "campfire_cooking" => {
            wrapper.passthrough(STRING)?; // Group
            wrapper.passthrough(VAR_INT)?; // Category in the book
            ingredients(rules, wrapper, context, 1)?;
            item(rules, wrapper, context, false)?;
            wrapper.passthrough(FLOAT)?; // Experience
            wrapper.passthrough(VAR_INT)?; // Time
            Ok(())
        }
        "stonecutting" => {
            wrapper.passthrough(STRING)?; // Group
            ingredients(rules, wrapper, context, 1)?;
            item(rules, wrapper, context, false)
        }
        "smithing" => {
            ingredients(rules, wrapper, context, 2)?;
            item(rules, wrapper, context, false)
        }
        "smithing_transform" => {
            ingredients(rules, wrapper, context, 3)?;
            item(rules, wrapper, context, false)
        }
        "smithing_trim" => ingredients(rules, wrapper, context, 3),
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
fn ingredients(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, count: i32) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    for _ in 0..count {
        let items: &mut Vec<Item> = wrapper.passthrough_and_map(&before.items, &after.items)?;
        items.iter_mut().try_for_each(|it| to_client(rules, context, it, false))?;
    }
    Ok(())
}
