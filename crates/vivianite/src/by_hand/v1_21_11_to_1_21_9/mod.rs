//! What a dimension and a biome look like stood in many places before 1.21.11, some of which the client needs

use crate::java::{self, NULL, Tags};
use crate::nbt::{Compound, List, Tag};
use crate::rewriter::nbt::{find, find_compound, find_compounds, is_key};
use crate::{Error, ErrorKind};

const TRUE: Tag = Tag::Byte(1);
const FALSE: Tag = Tag::Byte(0);
const END_FOG_COLOR: i32 = 10518688;
const OVERWORLD_FOG_COLOR: i32 = -4138753;
const OVERWORLD_SKY_COLOR: i32 = 7907327;
const WATER_FOG_COLOR: i32 = -16448205;
const NOT_A_COLOR: ErrorKind = ErrorKind::Malformed("a color");

// Instead of: Protocol1_21_11To1_21_9.registerPackets/0 dimension_type #b1397797
pub(crate) fn handle_dimension(key: &str, tag: &mut Compound) -> Result<(), Error> {
    let (effects, is_natural) = if is_key(Some(key), "the_nether")? {
        ("minecraft:the_nether", FALSE)
    } else if is_key(Some(key), "the_end")? {
        ("minecraft:the_end", FALSE)
    } else {
        ("minecraft:overworld", TRUE)
    };
    tag.put("effects", Tag::String(effects.into()));
    tag.put("natural", is_natural);

    let attribute = |tag: &mut Compound, name| tag.compound_mut("attributes").and_then(|it| find(it, name)).cloned();
    if let Some(height) = attribute(tag, "visual/cloud_height") {
        tag.put("cloud_height", height);
    }
    let has_raids = attribute(tag, "gameplay/can_start_raid");
    tag.put("has_raids", has_raids.unwrap_or(TRUE));
    let is_safe = match attribute(tag, "gameplay/piglins_zombify") {
        Some(it) if java::is_number(&it) => java::tag_to_byte(&it) == 0,
        Some(_) => return Err(ErrorKind::Malformed("a tag that is no number").into()),
        None => false,
    };
    tag.put("piglin_safe", if is_safe { TRUE } else { FALSE });
    let respawns = attribute(tag, "gameplay/respawn_anchor_works");
    tag.put("respawn_anchor_works", respawns.unwrap_or(FALSE));
    let bed_works = match attribute(tag, "gameplay/bed_rule") {
        Some(Tag::Compound(rule)) => rule.boolean("can_sleep") || rule.boolean("can_set_spawn"),
        Some(_) => return Err(ErrorKind::Malformed("a rule for beds").into()),
        None => true,
    };
    tag.put("bed_works", if bed_works { TRUE } else { FALSE });
    let is_hot = attribute(tag, "gameplay/fast_lava");
    tag.put("ultrawarm", is_hot.unwrap_or(FALSE));
    Ok(())
}

/// `mapColor`: a list of parts or the text of a number
fn color(tag: &Tag) -> Result<Tag, Error> {
    match tag {
        Tag::List(parts) => {
            let part = |index: usize, bits: u32| {
                let part = parts.tags().get(index).filter(|it| java::is_number(it)).ok_or(NOT_A_COLOR)?;
                Ok::<_, Error>(((java::tag_to_float(part) * 255.0) as i32) << bits)
            };
            Ok(Tag::Int(255 << 24 | part(0, 16)? | part(1, 8)? | part(2, 0)?))
        }
        Tag::String(text) => {
            let text = text.to_utf8();
            let mut letters = text.chars();
            // Java leaves out the first UTF-16 unit, half a letter is no number
            letters.next().filter(|it| it.len_utf16() == 1).ok_or(NOT_A_COLOR)?;
            Ok(Tag::Int(i32::from_str_radix(letters.as_str(), 16).map_err(|_| NOT_A_COLOR)?))
        }
        it => Ok(it.clone()),
    }
}

/// `mapColor` with a color for modifiers: they change the one of the dimension, which a biome can't do in older versions
fn color_or(tag: &Tag, base: i32) -> Result<Tag, Error> {
    if matches!(tag, Tag::Compound(_)) { Ok(Tag::Int(base)) } else { color(tag) }
}

// Instead of: Protocol1_21_11To1_21_9.registerPackets/0 worldgen/biome #ca8ff64b
pub(crate) fn handle_biome(key: &str, tag: &mut Compound) -> Result<(), Error> {
    let effects = tag.compound_mut("effects").ok_or(NULL)?;
    for (name, otherwise) in [("water_color", Some(4159204)), ("foliage_color", None), ("dry_foliage_color", None), ("grass_color", None)] {
        if let Some(color) = find(effects, name).map(|it| color(it)).transpose()?.or(otherwise.map(Tag::Int)) {
            effects.put(name, color);
        }
    }

    let mut attributes = match tag.remove("attributes") {
        Some(Tag::Compound(it)) => Some(it),
        Some(_) => return Err(ErrorKind::Malformed("attributes that are none").into()),
        None => None,
    };
    let effects = tag.compound_mut("effects").ok_or(NULL)?;
    let fog = if is_key(Some(key), "the_end")? { END_FOG_COLOR } else { OVERWORLD_FOG_COLOR };
    for (old, new, base, otherwise) in [
        ("visual/sky_color", "sky_color", OVERWORLD_SKY_COLOR, 0),
        ("visual/water_fog_color", "water_fog_color", WATER_FOG_COLOR, WATER_FOG_COLOR),
        ("visual/fog_color", "fog_color", fog, fog),
    ] {
        let found = attributes.as_mut().and_then(|it| find(it, old)).map(|it| color_or(it, base)).transpose()?;
        effects.put(new, found.unwrap_or(Tag::Int(otherwise)));
    }
    let Some(attributes) = &mut attributes else { return Ok(()) };

    if let Some(music) = find_compound(attributes, "audio/background_music").and_then(|it| it.compound("default")) {
        let mut data = Compound::new();
        for name in ["max_delay", "min_delay", "sound"] {
            if let Some(it) = music.get(name) {
                data.put(name, it.clone());
            }
        }
        data.put("replace_current_music", FALSE);
        let mut entry = Compound::new();
        entry.put("data", Tag::Compound(data));
        entry.put("weight", Tag::Int(1));
        effects.put("music", Tag::List(List::from_tags(vec![Tag::Compound(entry)])));
    }
    if let Some(sounds) = find_compound(attributes, "audio/ambient_sounds") {
        for (old, new) in [("loop", "ambient_sound"), ("mood", "mood_sound"), ("additions", "additions_sound")] {
            let found = match sounds.get(old) {
                // Back to a single one
                Some(Tag::List(all)) if old == "additions" => all.tags().first(),
                it => it,
            };
            if let Some(it) = found {
                effects.put(new, it.clone());
            }
        }
    }
    let particles = find_compounds(attributes, "visual/ambient_particles");
    if let Some(first) = particles.and_then(|it| it.iter_mut().next()).and_then(Tag::as_compound_mut) {
        let mut options = Compound::new();
        options.put("probability", first.get("probability").cloned().ok_or(NULL)?);
        options.put("options", Tag::Compound(first.compound("particle").cloned().ok_or(NULL)?));
        effects.put("particle", Tag::Compound(options));
    }
    Ok(())
}
