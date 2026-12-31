//! What blocks, enchantments and channels were called until 1.12.2 and are called since 1.13
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/data/BlockIdData.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/data/MappingData1_13.java

use crate::Error;
use crate::data::tables::{BLOCK_NAMES_1_12, BLOCKS_1_12_TO_1_13, BLOCKS_1_13_TO_1_12, CHANNELS_1_12_TO_1_13, ENCHANTMENTS_1_12};
use crate::java::{NULL, length, namespaced, substring};
use crate::key::Key;

// Instead of: BlockIdData.numberIdToString/0 #9b9f0e35
pub(crate) fn block_of_number(id: i32) -> Option<String> {
    BLOCK_NAMES_1_12.get(id).map(String::from)
}

/// All that a block of 1.12 became
// Instead of: BlockIdData.blockIdMapping/0 #9b9f0e35
pub(crate) fn new_blocks(name: &str) -> Option<Vec<String>> {
    BLOCKS_1_12_TO_1_13.get(name).map(|it| it.split(' ').map(String::from).collect())
}

/// All that a block was in 1.12
// Instead of: BlockIdData.fallbackReverseMapping/0 #9b9f0e35
pub(crate) fn old_blocks(name: impl AsRef<str>) -> Option<Vec<String>> {
    BLOCKS_1_13_TO_1_12.get(name.as_ref()).map(|it| it.split(' ').map(String::from).collect())
}

// Instead of: MappingData1_13.oldEnchantmentsIds/0 #10245ca0
pub(crate) fn enchantment(id: i16) -> Option<String> {
    ENCHANTMENTS_1_12.get(id.into()).map(String::from)
}

pub(crate) fn enchantment_back(name: &str) -> Option<i16> {
    let place = ENCHANTMENTS_1_12.names.iter().position(|it| it == name)?;
    ENCHANTMENTS_1_12.ids.iter().nth(place).map(|it| it as i16)
}

// Instead of: MappingData1_13.validateNewChannel/1 #76d989de
pub(crate) fn valid_channel(name: &str) -> Result<Option<String>, Error> {
    Ok(Key::parse(name).is_ok().then(|| namespaced(name)))
}

/// The names that all versions have for the same thing
const CHANNELS: [(&str, &str); 8] = [
    ("MC|TrList", "minecraft:trader_list"),
    ("MC|Brand", "minecraft:brand"),
    ("MC|BOpen", "minecraft:book_open"),
    ("MC|DebugPath", "minecraft:debug/paths"),
    ("MC|DebugNeighborsUpdate", "minecraft:debug/neighbors_update"),
    ("REGISTER", "minecraft:register"),
    ("UNREGISTER", "minecraft:unregister"),
    ("BungeeCord", "bungeecord:main"),
];

// Instead of: ItemPacketRewriter1_13.getNewPluginChannelId/1 #1448910f
pub(crate) fn new_channel(old: &str) -> Result<Option<String>, Error> {
    if old == "bungeecord:main" {
        return Ok(None);
    }
    let known = CHANNELS.iter().find(|it| it.0 == old).map(|it| it.1);
    match known.or_else(|| CHANNELS_1_12_TO_1_13.get(old)) {
        Some(new) => Ok(Some(new.into())),
        None => valid_channel(old),
    }
}

/// Channels had names of 20 characters at most
// Instead of: ItemPacketRewriter1_13.getOldPluginChannelId/1 #45c1a134
pub(crate) fn old_channel(new: Option<&str>) -> Result<Option<String>, Error> {
    let Some(new) = valid_channel(new.ok_or(NULL)?)? else { return Ok(None) };
    if let Some((old, _)) = CHANNELS.iter().find(|it| it.1 == new) {
        return Ok(Some((*old).into()));
    }
    let known = &CHANNELS_1_12_TO_1_13.0;
    // Pairs, the new name is the second one
    if let Some(place) = known.iter().skip(1).step_by(2).position(|it| it == new) {
        return Ok(known.get(place * 2).map(String::from));
    }
    Ok(Some(if length(&new) > 20 { substring(&new, 0, Some(20))? } else { new }))
}
