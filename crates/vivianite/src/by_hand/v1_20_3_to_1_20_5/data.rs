use crate::Error;
use crate::generated::v1_20_3_to_1_20_5::potion_effects1_20_5::POTION_EFFECTS;
use crate::java::prelude::*;
use crate::key::strip_minecraft_namespace;

// Instead of: PotionEffects1_20_5.keyToId/1 #8461b010
// Needs: PotionEffects1_20_5.POTION_EFFECTS
pub(crate) fn potion_effect(key: &str) -> Result<i32, Error> {
    let key = strip_minecraft_namespace(key);
    Ok(POTION_EFFECTS.iter().position(|it| *it == key).map_or(-1, |it| it as i32))
}

/// Gives the tag itself, which others change then
// Instead of: StructuredDataConverter.getOrCreate/2 #e54ad29d
pub(crate) fn get_or_create<'a>(tag: &'a mut Compound, key: &str) -> Result<&'a mut Compound, Error> {
    if tag.compound(key).is_none() {
        tag.put(key, Tag::Compound(Compound::new()));
    }
    tag.compound_mut(key).ok_or(NULL.into())
}

/// From one item to another one, and how many of each fit into a slot. All others have 64.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_3to1_20_5/data/MaxStackSize1_20_3.java
const STACKS: &[(i32, i32, i32)] = &[
    (521, 537, 1),
    (764, 790, 1),
    (793, 793, 1),
    (795, 795, 1),
    (797, 797, 1),
    (814, 843, 1),
    (846, 846, 1),
    (853, 876, 1),
    (883, 905, 16),
    (906, 908, 1),
    (909, 909, 16),
    (911, 917, 1),
    (924, 924, 16),
    (927, 928, 1),
    (930, 930, 1),
    (960, 976, 1),
    (980, 980, 1),
    (990, 990, 16),
    (995, 995, 1),
    (1085, 1085, 1),
    (1086, 1086, 16),
    (1107, 1107, 1),
    (1113, 1113, 1),
    (1116, 1116, 16),
    (1117, 1120, 1),
    (1123, 1123, 1),
    (1126, 1141, 16),
    (1149, 1149, 1),
    (1151, 1151, 1),
    (1154, 1156, 1),
    (1159, 1176, 1),
    (1178, 1178, 1),
    (1182, 1183, 1),
    (1185, 1191, 1),
    (1212, 1212, 16),
    (1256, 1256, 1),
];

// Instead of: MaxStackSize1_20_3.getMaxStackSize/1 #f979e22a
pub(crate) fn max_stack_size(item: i32) -> i32 {
    let next = STACKS.partition_point(|it| it.0 <= item);
    next.checked_sub(1).and_then(|it| STACKS.get(it)).filter(|it| item <= it.1).map_or(64, |it| it.2)
}
