// Needs: PotionEffects1_20_2.POTION_EFFECTS
use crate::Error;
use crate::generated::v1_20_to_1_20_2::potion_effects1_20_2::POTION_EFFECTS;
use crate::key::strip_minecraft_namespace;

/// Java has a map for it, with -1 for all others
// Instead of: PotionEffects1_20_2.keyToId/1 #66cd6e3d
pub(crate) fn key_to_id(key: &str) -> Result<i32, Error> {
    let key = strip_minecraft_namespace(key);
    Ok(POTION_EFFECTS.iter().position(|it| *it == key).map_or(-1, |it| it as i32))
}
