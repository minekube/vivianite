//! What 26.2 doesn't know of the items and recipes of 26.3

use crate::by_hand::v26_2_to_26_3::{DIRECTIONAL_WHEN_SAVED, DIRECTIONAL_WHEN_USED};
use crate::generated::v26_3_to_26_2::RULES;
use crate::item::components::{
    CONSUMABLE1_21_11, CONSUMABLE26_3, DEATH_PROTECTION1_21_2, DEATH_PROTECTION26_3, SIGN_TEXT_BACK, SIGN_TEXT_FRONT, change_teleports,
};
use crate::item::{Component, Data, Entries};
use crate::java::Tags as _;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::rewriter::nbt::compound;
use crate::types::{BOOLEAN, HOLDER_SET, HolderSet, STRING, TAG, Type, VAR_INT};
use crate::{Error, ErrorKind, Input, Wrapper};

// Maps, which had a color in the item and another name

const OCEAN_MONUMENT: i32 = 0x3A7265;
const WOODLAND_MANSION: i32 = 0x524C44;
const TRIAL_CHAMBERS: i32 = 0xC26B4C;
const LIGHT_GRAY: i32 = 0x999999;
const BURIED_TREASURE: i32 = 0x463F2E;

/// Their names, colors and what they were called before
static MAPS: [(&str, i32, &str); 16] = [
    ("ocean_monument_map", OCEAN_MONUMENT, "filled_map.monument"),
    ("woodland_mansion_map", WOODLAND_MANSION, "filled_map.mansion"),
    ("buried_trial_chambers_map", TRIAL_CHAMBERS, "filled_map.trial_chambers"),
    ("buried_treasure_map", BURIED_TREASURE, "filled_map.buried_treasure"),
    ("desert_village_map", LIGHT_GRAY, "filled_map.village_desert"),
    ("plains_village_map", LIGHT_GRAY, "filled_map.village_plains"),
    ("savanna_village_map", LIGHT_GRAY, "filled_map.village_savanna"),
    ("snowy_village_map", LIGHT_GRAY, "filled_map.village_snowy"),
    ("taiga_village_map", LIGHT_GRAY, "filled_map.village_taiga"),
    ("jungle_pyramid_map", LIGHT_GRAY, "filled_map.explorer_jungle"),
    ("swamp_hut_map", LIGHT_GRAY, "filled_map.explorer_swamp"),
    ("buried_ancient_city_map", 0x055866, ""),
    ("desert_pyramid_map", 0xE5A038, ""),
    ("warm_ocean_ruins_map", 0x159F9B, ""),
    ("buried_mineshaft_map", 0x7A5B3E, ""),
    ("abandoned_camp_map", 0xD35400, ""),
];

fn map(id: i32) -> Option<&'static (&'static str, i32, &'static str)> {
    let name = RULES.data().items.as_ref()?.name(id)?;
    MAPS.iter().find(|it| it.0 == name)
}

// Instead of: BlockItemPacketRewriter26_3.mapTints/0 #da0fb2c8
pub(crate) fn map_tint(id: i32) -> i32 {
    map(id).map_or(-1, |it| it.1)
}

// Instead of: BlockItemPacketRewriter26_3.legacyMapNames/0 #cc151242
pub(crate) fn legacy_map_name(id: i32) -> Option<Compound> {
    let (_, _, name) = map(id).filter(|it| !it.2.is_empty())?;
    let mut text = Compound::new();
    text.put("translate", Tag::String((*name).into()));
    Some(text)
}

// Instead of: BlockItemPacketRewriter26_3.abandonedCampMapId/0 #590b1701
pub(crate) fn abandoned_camp_map() -> i32 {
    RULES.data().items.as_ref().and_then(|it| it.id("abandoned_camp_map")).unwrap_or(-1)
}

// Effects of what somebody eats

// Instead of: BlockItemPacketRewriter26_3.backupInconvertibleData/4 consumable #0c5cc27d
pub(crate) fn save_consumable(entries: &mut Entries, backup: &mut Compound) -> Result<(), Error> {
    save_directional(entries, &CONSUMABLE26_3, backup, "consumable_effects")
}

// Instead of: BlockItemPacketRewriter26_3.backupInconvertibleData/4 deathProtection #08425f95
pub(crate) fn save_death_protection(entries: &mut Entries, backup: &mut Compound) -> Result<(), Error> {
    save_directional(entries, &DEATH_PROTECTION26_3, backup, "death_protection_effects")
}

fn save_directional(entries: &Entries, of: &'static Component, backup: &mut Compound, key: &str) -> Result<(), Error> {
    let Some(bytes) = entries.bytes(of) else { return Ok(()) };
    let mut places = Vec::new();
    change_teleports(of, bytes, |place, value, _| {
        if value.last() == Some(&1) {
            places.push(place);
        }
    })?;
    if !places.is_empty() {
        backup.put(key, Tag::IntArray(places.into()));
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter26_3.restoreBackupData/3 consumable #ed8fdf69
pub(crate) fn restore_consumable(entries: &mut Entries, backup: &mut Compound) -> Result<(), Error> {
    restore_directional(entries, &CONSUMABLE1_21_11, &DIRECTIONAL_WHEN_USED, backup, "consumable_effects");
    Ok(())
}

// Instead of: BlockItemPacketRewriter26_3.restoreBackupData/3 deathProtection #d7320952
pub(crate) fn restore_death_protection(entries: &mut Entries, backup: &mut Compound) -> Result<(), Error> {
    restore_directional(entries, &DEATH_PROTECTION1_21_2, &DIRECTIONAL_WHEN_SAVED, backup, "death_protection_effects");
    Ok(())
}

/// `upgradeData` looks at them
fn restore_directional(entries: &mut Entries, of: &'static Component, note: &'static Component, backup: &Compound, key: &str) {
    if entries.get(of).is_some()
        && let Some(Tag::IntArray(places)) = backup.get(key)
    {
        entries.put(crate::item::Entry { kind: note, id: -1, data: Data::Places(places.to_vec()) });
    }
}

// Signs

// Instead of: BlockItemPacketRewriter26_3.backupInconvertibleData/4 SIGN_TEXT_FRONT #852f60c0
pub(crate) fn save_front(backup: &mut Compound, entries: &mut Entries) -> Result<(), Error> {
    save_sign(backup, "sign_text_front", entries.bytes(&SIGN_TEXT_FRONT))
}

// Instead of: BlockItemPacketRewriter26_3.backupInconvertibleData/4 SIGN_TEXT_BACK #439104e5
pub(crate) fn save_back(backup: &mut Compound, entries: &mut Entries) -> Result<(), Error> {
    save_sign(backup, "sign_text_back", entries.bytes(&SIGN_TEXT_BACK))
}

const LINES: i32 = 4;

/// `saveSignText`
fn save_sign(backup: &mut Compound, key: &str, bytes: Option<&[u8]>) -> Result<(), Error> {
    let Some(bytes) = bytes else { return Ok(()) };
    let input = &mut Input::new(bytes, Input::CLIENTBOUND_DEPTH);
    let messages = |input: &mut Input<'_>| -> Result<Tag, Error> {
        // Texts can be of different kinds, which a list can't have
        let mut tag = Compound::new();
        tag.put("length", Tag::Int(LINES));
        for line in 0..LINES {
            if let Some(text) = TAG.read(input)? {
                tag.put(line.to_string(), text);
            }
        }
        Ok(Tag::Compound(tag))
    };
    let mut tag = Compound::new();
    tag.put("messages", messages(input)?);
    if BOOLEAN.read(input)? {
        tag.put("filtered_messages", messages(input)?);
    }
    tag.put("color", Tag::Int(VAR_INT.read(input)?));
    tag.put("has_glowing_text", Tag::Byte(BOOLEAN.read(input)?.into()));
    backup.put(key, Tag::Compound(tag));
    Ok(())
}

// Instead of: BlockItemPacketRewriter26_3.restoreBackupData/3 SIGN_TEXT_FRONT #109b3199
pub(crate) fn restore_front(entries: &mut Entries, backup: &mut Compound) -> Result<(), Error> {
    restore_sign(entries, &SIGN_TEXT_FRONT, compound(backup, "sign_text_front"))
}

// Instead of: BlockItemPacketRewriter26_3.restoreBackupData/3 SIGN_TEXT_BACK #9810ec28
pub(crate) fn restore_back(entries: &mut Entries, backup: &mut Compound) -> Result<(), Error> {
    restore_sign(entries, &SIGN_TEXT_BACK, compound(backup, "sign_text_back"))
}

/// `restoreSignText`
fn restore_sign(entries: &mut Entries, kind: &'static Component, tag: Option<&mut Compound>) -> Result<(), Error> {
    let Some(tag) = tag else { return Ok(()) };
    let mut bytes = Vec::new();
    let Some(messages) = compound(tag, "messages") else { return Ok(()) };
    restore_messages(messages, &mut bytes)?;
    let filtered = compound(tag, "filtered_messages");
    BOOLEAN.write(&mut bytes, &filtered.is_some())?;
    if let Some(messages) = filtered {
        restore_messages(messages, &mut bytes)?;
    }
    VAR_INT.write(&mut bytes, &tag.int("color"))?;
    BOOLEAN.write(&mut bytes, &tag.boolean("has_glowing_text"))?;
    entries.set(kind, Data::Bytes(bytes), entries.lookup());
    Ok(())
}

/// `messagesFromTag`, which takes as many as the client says
fn restore_messages(tag: &mut Compound, bytes: &mut Vec<u8>) -> Result<(), Error> {
    const LIMIT: i32 = 256;
    let length = tag.int("length");
    if !(0..=LIMIT).contains(&length) {
        return Err(ErrorKind::Limit("the lines of a sign").into());
    }
    (0..length).try_for_each(|line| TAG.write(bytes, &tag.remove(&line.to_string())))
}

// Numbers

/// A list of numbers that all are written as a tag, from one or many
// Needs: RegistryDataRewriter26_3.toNumberProvider/1
// Instead of: RegistryDataRewriter26_3.toNumberProviderList/1 #0db12e39
pub(crate) fn to_number_provider_list(tag: &mut Tag) -> Result<Option<Tag>, Error> {
    let elements = if let Tag::List(list) = tag { list.tags().to_vec() } else { vec![tag.clone()] };
    let mut list = List::of(TagKind::Compound);
    for element in elements {
        let provider = match crate::generated::v26_3_to_26_2::registry_data_rewriter26_3::to_number_provider(element)? {
            None => return Ok(None),
            Some(Tag::Compound(it)) => it,
            Some(value) => {
                let mut constant = Compound::new();
                constant.put("type", Tag::String("minecraft:constant".into()));
                constant.put("value", value);
                constant
            }
        };
        crate::java::add(&mut list, Tag::Compound(provider))?;
    }
    Ok(Some(Tag::List(list)))
}

// Recipes

/// `handleSlotDisplay`: tags of 26.2 have a name, so items without one are sent one by one
// Instead of: Protocol26_3To26_2.At97.handleSlotDisplay/1 #ea08d121
pub(crate) fn slot_display(wrapper: &mut Wrapper<'_>, name: &str) -> Result<bool, Error> {
    if name != "tag" {
        return Ok(false);
    }
    let displays = RULES.data().slot_displays.as_ref().ok_or(MISSING)?;
    let new = |name| displays.mapped_id(name).unwrap_or(-1);
    match wrapper.read(HOLDER_SET)? {
        HolderSet::Tag(tag) => {
            wrapper.write(VAR_INT, displays.id(name).and_then(|it| displays.ids.get(it)).unwrap_or(-1));
            wrapper.write(STRING, tag);
        }
        HolderSet::Ids(ids) => {
            wrapper.write(VAR_INT, new("composite"));
            wrapper.write(VAR_INT, ids.len() as i32);
            for id in ids {
                wrapper.write(VAR_INT, new("item"));
                wrapper.write(VAR_INT, crate::rewriter::recipe::new_item(RULES, id));
            }
        }
    }
    Ok(true)
}

const MISSING: ErrorKind = ErrorKind::Malformed("the displays of slots");
