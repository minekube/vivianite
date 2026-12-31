//! Blocks and items that an old client doesn't know, by numbers and data, up to 1.12: each has another one in its place
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/LegacyBlockItemRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/data/MappedLegacyBlockItem.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_12to1_11_1/data/BlockColors1_11_1.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityObjectData.java
// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/rewriter/VRBlockItemRewriter.java

use super::Rules;
use super::item::backup_name;
use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::OldChunk;
use crate::data::{LegacyItem, LegacyItems, ObjectType};
use crate::item::Item;
use crate::java::{NULL, Tags, tag_to_int};
use crate::nbt::{Compound, Tag, Text};
use crate::{Context, Error, ErrorKind};
use std::collections::HashSet;

/// `EntityObjectData`
#[derive(Debug, Clone, Copy)]
pub(crate) struct Object {
    pub id: i32,
    /// Or -1 to keep it
    pub data: i32,
}

/// `getObjectData`
pub(crate) fn object(rules: Rules, of_type: ObjectType) -> Option<Object> {
    rules.object_replacements().iter().find(|it| it.0 == of_type).map(|it| it.1)
}

/// What a step does with a block of a chunk that has more than its number
pub(crate) type BlockEntityHandler = fn(tag: &mut Compound) -> Result<(), Error>;

const COLORS: [&str; 16] = [
    "White",
    "Orange",
    "Magenta",
    "Light Blue",
    "Yellow",
    "Lime",
    "Pink",
    "Gray",
    "Light Gray",
    "Cyan",
    "Purple",
    "Blue",
    "Brown",
    "Green",
    "Red",
    "Black",
];

/// `BlockColors1_11_1.get`
fn color(data: i16) -> &'static str {
    usize::try_from(data).ok().and_then(|it| COLORS.get(it)).copied().unwrap_or("Unknown color")
}

fn table(rules: Rules) -> Result<&'static LegacyItems, Error> {
    rules.legacy_items().ok_or(NULL.into())
}

pub(crate) fn mapped_item(rules: Rules, id: i32, data: i32) -> Result<Option<&'static LegacyItem>, Error> {
    Ok(LegacyItems::get(table(rules)?.items, id, data))
}

/// `IdAndData`
#[derive(Debug, Clone, Copy)]
pub(crate) struct Block {
    pub id: i32,
    pub data: i32,
}

/// `handleBlock`
pub(crate) fn block(rules: Rules, id: i32, data: i32) -> Result<Option<Block>, Error> {
    let Some(new) = LegacyItems::get(table(rules)?.blocks, id, data) else {
        // The block of a handler is in the table of Java, and stands for itself
        return if handler(rules, id).is_some() { checked(id, data).map(Some) } else { Ok(None) };
    };
    // For some blocks the data can still be useful
    if new.data == -1 { checked(new.id, data).map(Some) } else { Ok(Some(Block { id: new.id, data: new.data.into() })) }
}

fn checked(id: i32, data: i32) -> Result<Block, Error> {
    if (0..16).contains(&data) { Ok(Block { id, data }) } else { Err(ErrorKind::Malformed("the data of a block").into()) }
}

/// `handleBlockId`
pub(crate) fn block_id(rules: Rules, raw: i32) -> Result<i32, Error> {
    Ok(block(rules, raw >> 4, raw & 15)?.map_or(raw, |it| it.id << 4 | it.data & 15))
}

fn handler(rules: Rules, id: i32) -> Option<BlockEntityHandler> {
    rules.legacy_block_entity().filter(|it| it.0 == id).map(|it| it.1)
}

pub(crate) fn to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    let Some(new) = mapped_item(rules, item.id, item.data.into())? else { return super::tagged_item::to_client(rules, context, item) };
    let original = item.data;
    let tag = item.tag.get_or_insert_default();
    tag.put(backup_name(rules, "id"), Tag::Int(item.id));
    item.id = new.id;
    if new.data != -1 {
        item.data = new.data;
        tag.put(backup_name(rules, "data"), Tag::Short(original));
    }
    let Some(name) = new.name else { return Ok(()) };
    if tag.compound("display").is_none() {
        tag.put("display", Tag::Compound(Compound::new()));
    }
    let display = tag.compound_mut("display").ok_or(NULL)?;
    if display.text("Name").is_none() {
        display.put("Name", Tag::String(name.into()));
        display.put(backup_name(rules, "customName"), Tag::Byte(0));
    }
    let shown = display.text_tag("Name").ok_or(NULL)?;
    if shown.to_utf8().contains("%vb_color%") {
        let shown = replace(shown, "%vb_color%", color(original));
        display.put("Name", Tag::String(shown));
    }
    Ok(())
}

/// Leaves what isn't valid in a text as it is
fn replace(text: &Text, old: &str, new: &str) -> Text {
    let (bytes, old) = (text.as_bytes(), old.as_bytes());
    let mut all = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((first, after)) = rest.split_first() {
        if let Some(behind) = rest.strip_prefix(old) {
            all.extend_from_slice(new.as_bytes());
            rest = behind;
        } else {
            all.push(*first);
            rest = after;
        }
    }
    Text::from_bytes(all)
}

pub(crate) fn to_server(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    super::tagged_item::to_server(rules, context, item)?;
    let Some(tag) = &mut item.tag else { return Ok(()) };
    if let Some(Tag::Int(id)) = tag.remove(&backup_name(rules, "id")) {
        item.id = id;
    }
    if let Some(Tag::Short(data)) = tag.remove(&backup_name(rules, "data")) {
        item.data = data;
    }
    Ok(())
}

const fn place(x: usize, y: usize, z: usize) -> usize {
    y << 8 | z << 4 | x
}

/// `handleChunk`
pub(crate) fn chunk(rules: Rules, chunk: &mut OldChunk) -> Result<(), Error> {
    let mut known = HashSet::new();
    for tag in &mut chunk.block_entities {
        let tag = tag.as_mut().ok_or(NULL)?;
        let number = |name: &str| tag.number_tag(name).map(tag_to_int);
        let (Some(x), Some(y), Some(z)) = (number("x"), number("y"), number("z")) else { continue };
        let (x, z) = ((x & 15) as usize, (z & 15) as usize);
        let y = y as i16;
        known.insert((x, y, z));
        let Some(y) = usize::try_from(y).ok().filter(|it| *it < 256) else { continue };
        let Some(section) = chunk.sections.get(y >> 4).ok_or(ErrorKind::Malformed("a section"))? else { continue };
        let block = section.blocks.id(place(x, y & 15, z))?;
        if let Some(handler) = handler(rules, block >> 4) {
            handler(tag)?;
        }
    }

    for (index, section) in chunk.sections.iter_mut().enumerate() {
        let Some(section) = section else { continue };
        let has_handler = section.blocks.ids().iter().any(|it| handler(rules, it >> 4).is_some());
        section.blocks.try_set_ids(|it| block_id(rules, it))?;
        if !has_handler {
            continue;
        }
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    let Some(handler) = handler(rules, section.blocks.id(place(x, y, z))? >> 4) else { continue };
                    let y = y + (index << 4);
                    if known.contains(&(x, y as i16, z)) {
                        continue;
                    }
                    let mut tag = Compound::new();
                    tag.put("x", Tag::Int((x as i32).wrapping_add(chunk.x << 4)));
                    tag.put("y", Tag::Int(y as i32));
                    tag.put("z", Tag::Int((z as i32).wrapping_add(chunk.z << 4)));
                    handler(&mut tag)?;
                    chunk.block_entities.push(Some(tag));
                }
            }
        }
    }
    Ok(())
}
const _: () = assert!(BLOCKS_PER_SECTION == place(15, 15, 15) + 1);
