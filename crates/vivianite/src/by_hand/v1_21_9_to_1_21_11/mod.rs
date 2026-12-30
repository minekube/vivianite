//! What a dimension and a biome look like is in attributes of the environment since 1.21.11

use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::rewriter::nbt::is_key;
use crate::{Error, ErrorKind};

const TRUE: Tag = Tag::Byte(1);
const FALSE: Tag = Tag::Byte(0);
/// `REMOVE_SKY_COLOR_FROM_BIOMES`: their fog is seen instead
const WITHOUT_SKY_COLOR: [&str; 5] = ["warped_forest", "basalt_deltas", "nether_wastes", "soul_sand_valley", "crimson_forest"];

fn text(text: &str) -> Tag {
    Tag::String(text.into())
}

fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    let mut tag = Compound::new();
    for (name, it) in entries {
        tag.put(name, it);
    }
    Tag::Compound(tag)
}

fn timelines<const N: usize>(names: [&str; N]) -> Tag {
    Tag::List(List::from_tags(names.into_iter().map(text).collect()))
}

/// `addAmbientCaveSound`
fn cave_sound() -> Tag {
    let mood = [
        ("tick_delay", Tag::Int(6000)),
        ("offset", Tag::Float(2.0)),
        ("sound", text("ambient.cave")),
        ("block_search_extent", Tag::Int(8)),
    ];
    compound([("mood", compound(mood))])
}

/// `backgroundMusicEntry`
fn music(sound: &str, min_delay: i32) -> Tag {
    compound([("max_delay", Tag::Int(24000)), ("sound", text(sound)), ("min_delay", Tag::Int(min_delay))])
}

/// `moveAttribute`, which leaves the old one where it is
fn attribute(base: &Compound, attributes: &mut Compound, old: &str, new: &str, otherwise: Tag) {
    attributes.put(new, base.get(old).cloned().unwrap_or(otherwise));
}

// Instead of: Protocol1_21_9To1_21_11.registerPackets/0 dimension_type #21b64fdc
pub(crate) fn handle_dimension(key: &str, tag: &mut Compound) -> Result<(), Error> {
    let mut attributes = Compound::new();
    // Its place is before what comes now
    tag.put("attributes", Tag::Compound(Compound::new()));
    if is_key(Some(key), "the_nether")? {
        tag.put("timelines", timelines(["villager_schedule"]));
        tag.put("skybox", text("none"));
        tag.put("cardinal_light", text("nether"));
        attributes.put("visual/sky_light_color", text("#7a7aff"));
        attributes.put("visual/fog_start_distance", Tag::Float(10.0));
        attributes.put("visual/fog_end_distance", Tag::Float(96.0));
        attributes.put("gameplay/sky_light_level", Tag::Float(4.0));
    } else if is_key(Some(key), "the_end")? {
        tag.put("timelines", timelines(["villager_schedule"]));
        tag.put("skybox", text("end"));
        attributes.put("visual/fog_color", text("#181318"));
        attributes.put("visual/sky_color", text("#000000"));
        attributes.put("visual/sky_light_color", text("#ac60cd"));
        attributes.put("audio/ambient_sounds", cave_sound());
        let music = compound([
            ("replace_current_music", TRUE),
            ("max_delay", Tag::Int(24000)),
            ("sound", text("music.end")),
            ("min_delay", Tag::Int(6000)),
        ]);
        attributes.put("audio/background_music", compound([("default", music)]));
    } else {
        tag.put("timelines", timelines(["day", "moon", "early_game"]));
        attributes.put("visual/fog_color", text("#c0d8ff"));
        attributes.put("visual/sky_color", text("#78a7ff"));
        attributes.put("audio/ambient_sounds", cave_sound());
        let music = compound([("default", music("music.game", 12000)), ("creative", music("music.creative", 12000))]);
        attributes.put("audio/background_music", music);
    }

    if tag.remove("fixed_time").is_some() {
        tag.put("has_fixed_time", TRUE);
    }
    if !tag.boolean("natural") {
        attributes.put("visual/sky_light_factor", Tag::Float(0.0));
    }
    if tag.boolean("ultrawarm") {
        attributes.put("visual/default_dripstone_particle", compound([("type", text("dripping_dripstone_lava"))]));
    }

    if let Some(height) = tag.get("cloud_height") {
        let height = Some(height).filter(|it| java::is_number(it)).ok_or(NULL)?;
        attributes.put("visual/cloud_color", text("#ccffffff"));
        attributes.put("visual/cloud_height", Tag::Float(java::tag_to_float(height)));
    }
    attribute(tag, &mut attributes, "has_raids", "gameplay/can_start_raid", TRUE);
    let is_safe = tag.get("piglin_safe").map(is_true).transpose()?;
    attributes.put("gameplay/piglins_zombify", if is_safe == Some(false) { TRUE } else { FALSE });
    attribute(tag, &mut attributes, "respawn_anchor_works", "gameplay/respawn_anchor_works", TRUE);
    attribute(tag, &mut attributes, "ultrawarm", "gameplay/fast_lava", FALSE);
    attribute(tag, &mut attributes, "ultrawarm", "gameplay/water_evaporates", FALSE);
    tag.put("attributes", Tag::Compound(attributes));
    Ok(())
}

/// `((NumberTag) tag).asBoolean()`
fn is_true(tag: &Tag) -> Result<bool, Error> {
    if java::is_number(tag) { Ok(java::tag_to_byte(tag) != 0) } else { Err(ErrorKind::Malformed("a tag that is no number").into()) }
}

/// Gives these entries of a tag new names, without those that it doesn't have
fn renamed<const N: usize>(from: &Compound, names: [(&str, &str); N]) -> Compound {
    let mut tag = Compound::new();
    for (old, new) in names {
        if let Some(it) = from.get(old) {
            tag.put(new, it.clone());
        }
    }
    tag
}

// Instead of: Protocol1_21_9To1_21_11.registerPackets/0 worldgen/biome #6078e05f
pub(crate) fn handle_biome(key: &str, tag: &mut Compound) -> Result<(), Error> {
    tag.put("attributes", Tag::Compound(Compound::new()));
    let mut attributes = Compound::new();
    let effects = tag.compound("effects").ok_or(NULL)?;
    if !WITHOUT_SKY_COLOR.contains(&strip_minecraft_namespace(key)) {
        attribute(effects, &mut attributes, "sky_color", "visual/sky_color", Tag::Int(0));
    }
    if !is_key(Some(key), "the_end")? {
        attribute(effects, &mut attributes, "water_fog_color", "visual/water_fog_color", Tag::Int(-16448205));
        attribute(effects, &mut attributes, "fog_color", "visual/fog_color", Tag::Int(0));
    }

    let music = effects.list_of("music", TagKind::Compound).and_then(|it| it.tags().first()).and_then(Tag::as_compound);
    if let Some(data) = music.and_then(|it| it.compound("data")) {
        let music = renamed(data, ["max_delay", "min_delay", "sound"].map(|it| (it, it)));
        attributes.put("audio/background_music", compound([("default", Tag::Compound(music))]));
    }
    let sounds = renamed(effects, [("mood_sound", "mood"), ("additions_sound", "additions"), ("ambient_sound", "loop")]);
    if !sounds.is_empty() {
        attributes.put("audio/ambient_sounds", Tag::Compound(sounds));
    }
    if let Some(particle) = effects.compound("particle") {
        let of = |name| particle.get(name).cloned().ok_or(NULL);
        let entry = compound([("probability", of("probability")?), ("particle", of("options")?)]);
        attributes.put("visual/ambient_particles", Tag::List(List::from_tags(vec![entry])));
    }
    tag.put("attributes", Tag::Compound(attributes));
    Ok(())
}
