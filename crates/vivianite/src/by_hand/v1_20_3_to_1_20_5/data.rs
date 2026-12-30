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
