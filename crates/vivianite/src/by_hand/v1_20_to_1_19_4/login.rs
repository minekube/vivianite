use crate::data::tables;
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag};
use crate::rewriter::nbt::compounds;
use crate::types::{BOOLEAN, LONG, NAMED_COMPOUND_TAG, OPTIONAL_GLOBAL_POSITION, VAR_INT};
use crate::{Context, Error, Wrapper};

const NEW_TRIM_PATTERNS: [&str; 5] = [
    "host_armor_trim_smithing_template",
    "raiser_armor_trim_smithing_template",
    "silence_armor_trim_smithing_template",
    "shaper_armor_trim_smithing_template",
    "wayfinder_armor_trim_smithing_template",
];

/// The client fails without trim patterns, which a 1.20 server doesn't have to send, and doesn't know the items of the new ones
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_20to1_19_4/data/BackwardsMappingData1_20.java
// Instead of: EntityPacketRewriter1_20.registerPackets/0 LOGIN #b3e2cc5b
pub(crate) fn login(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(LONG)?;
    for _ in 0..3 {
        wrapper.passthrough(VAR_INT)?;
    }
    for _ in 0..4 {
        wrapper.passthrough(BOOLEAN)?;
    }
    wrapper.passthrough(OPTIONAL_GLOBAL_POSITION)?;
    wrapper.read(VAR_INT)?; // Portal cooldown

    let registry = wrapper.get_mut(NAMED_COMPOUND_TAG, 0)?.as_mut().ok_or(NULL)?;
    let is_there = |registry: &Compound, name: &str| registry.compound(name).is_some();
    let name = if !is_there(registry, "minecraft:trim_pattern") && is_there(registry, "trim_pattern") {
        "trim_pattern"
    } else {
        "minecraft:trim_pattern"
    };
    if !is_there(registry, name) {
        registry.put(name, Tag::Compound(java::file(tables::TRIM_PATTERN_1_19_4)?.ok_or(NULL)?));
    }
    for entry in compounds(registry.compound_mut(name).ok_or(NULL)?, "value").ok_or(NULL)? {
        let element = entry.compound_mut("element").ok_or(NULL)?;
        let template = element.text("template_item").ok_or(NULL)?;
        if NEW_TRIM_PATTERNS.contains(&strip_minecraft_namespace(&template)) {
            element.put("template_item", Tag::String("minecraft:spire_armor_trim_smithing_template".into()));
        }
    }
    Ok(())
}
