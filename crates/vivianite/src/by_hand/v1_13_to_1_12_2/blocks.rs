//! Blocks that have a look of their own since 1.13, which the client finds in their block entity
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/data/BackwardsMappingData1_13.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/storage/BackwardsBlockStorage.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/storage/NoteBlockStorage.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/provider/BackwardsBlockEntityProvider.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/block_entity_handlers/BannerHandler.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/block_entity_handlers/BedHandler.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/block_entity_handlers/FlowerPotHandler.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/block_entity_handlers/PistonHandler.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/block_entity_handlers/SkullHandler.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/block_entity_handlers/SpawnerHandler.java

use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::{chunk_1_9_3, chunk_1_13};
use crate::data::tables::{PISTONS_1_13, V1_13_TO_1_12};
use crate::generated::v1_13_to_1_12_2::entity_name_mappings1_12_2::rewrite as old_entity;
use crate::generated::v1_13_to_1_12_2::protocol_storables1_13::ProtocolStorables1_13;
use crate::java::{self, NULL, Tags as _};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag, TagKind};
use crate::packets::clientbound_play_1_12_1::{BLOCK_ENTITY_DATA, BLOCK_UPDATE};
use crate::rewriter::block_storage::Blocks;
use crate::types::{BLOCK_CHANGE_ARRAY, BLOCK_POSITION1_8, BlockPosition, INT, NAMED_COMPOUND_TAG, UNSIGNED_BYTE, VAR_INT};
use crate::{Context, Error, Wrapper};

/// 1.12 never uses a comparator that has power, and both kinds of mushroom blocks have states there that no block can have
// Instead of: BackwardsMappingData1_13.checkValidity/3 #1befbc20
// Instead of: BackwardsMappingData1_13.getNewBlockStateId/1 #4fd0f753
pub(crate) fn old_state(id: i32) -> i32 {
    let old = V1_13_TO_1_12.block_states.as_ref().and_then(|it| it.ids.get(id)).unwrap_or(-1);
    match (id, old) {
        (5635..=5650, 2400..) => old - 16,
        (5635..=5650, _) => old,
        (_, 1595..=1597) => 1584,
        (_, 1611..=1613) => 1600,
        _ => old,
    }
}

/// `BackwardsMappingData1_13.pistonIds`: a state with the text that it has. Java also knows those of a piston with both of its properties
/// the other way round, but looks for them with a namespace that they don't have.
fn piston(state: &str) -> Option<i32> {
    PISTONS_1_13.get(state).map(old_state).filter(|it| *it != -1)
}

/// What a block was, for its block entity
// Instead of: BackwardsBlockStorage #a3d43cf0
#[derive(Debug, Clone, Default)]
pub(crate) struct BackwardsBlockStorage(Blocks<i32>);

impl BackwardsBlockStorage {
    /// Pots, beds, banners, spawners, skulls and pistons
    fn is_kept(block: i32) -> bool {
        matches!(block, 748..=1003 | 5265..=5286 | 6854..=7173 | 1647 | 5447..=5566 | 1028..=1039 | 1047..=1082 | 1099..=1110)
    }

    /// `checkAndStore`
    fn store(&mut self, position: BlockPosition, block: i32) -> Result<(), Error> {
        if Self::is_kept(block) {
            self.0.put(position, block)
        } else {
            self.0.remove(position);
            Ok(())
        }
    }
}

// Instead of: BackwardsBlockStorage.clear/0 #235d834d
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.0.clear();
    Ok(())
}

/// The note of a block is part of its state now, and comes before it is played
// Instead of: NoteBlockStorage #3368f1c0
#[derive(Debug, Clone, Default)]
pub(crate) struct NoteBlockStorage(Blocks<i32>);

// Instead of: NoteBlockStorage.clear/0 #237961f1
pub(crate) fn clear_notes(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ProtocolStorables1_13>()?.note_block_storage.0.clear();
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_13.registerPackets/0 BLOCK_EVENT #2cf8ea00
pub(crate) fn event(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    wrapper.passthrough(UNSIGNED_BYTE)?;
    wrapper.passthrough(UNSIGNED_BYTE)?;
    let block = wrapper.passthrough(VAR_INT)?;
    *block = match *block {
        73 => 25,
        99 => 33,
        92 => 29,
        142 => 54,
        305 => 146,
        249 => 130,
        257 => 138,
        140 => 52,
        472 => 209,
        // Boxes
        it @ 483..=498 => it - 483 + 219,
        it => it,
    };
    if *block == 25
        && let Some(state) = context.storage::<ProtocolStorables1_13>()?.note_block_storage.0.remove(position)
    {
        // With and without power
        let sound = (state - 249) / 2;
        wrapper.set(UNSIGNED_BYTE, 0, (sound / 24 + 1) as i16)?;
        wrapper.set(UNSIGNED_BYTE, 1, (sound % 24 + 1) as i16)?;
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_13.registerPackets/0 BLOCK_ENTITY_DATA #4e17e070
pub(crate) fn block_entity(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    let action = *wrapper.passthrough(UNSIGNED_BYTE)?;
    transform(context, position, wrapper.passthrough(NAMED_COMPOUND_TAG)?.as_mut().ok_or(NULL)?)?;
    // A conduit
    if action == 5 {
        wrapper.cancel();
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_13.registerPackets/0 FORGET_LEVEL_CHUNK #5ec5de38
pub(crate) fn forget_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    // What is too far away is somewhere else, as in Java
    let mut of_blocks = || Ok::<_, Error>(*wrapper.passthrough(INT)? << 4 >> 4);
    let (x, z) = (of_blocks()?, of_blocks()?);
    context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.0.remove_chunk(x, z);
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_13.registerPackets/0 BLOCK_UPDATE #ecbb7b17
pub(crate) fn block_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    let state = wrapper.passthrough(VAR_INT)?;
    let block = *state;
    *state = old_state(block);
    if (249..=748).contains(&block) {
        context.storage::<ProtocolStorables1_13>()?.note_block_storage.0.put(position, block)?;
    }
    context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.store(position, block)?;
    fill_pot(context, position, block)
}

// Instead of: BlockItemPacketRewriter1_13.registerPackets/0 CHUNK_BLOCKS_UPDATE #bf6e78f2
pub(crate) fn blocks_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (x, z) = (*wrapper.passthrough(INT)? << 4, *wrapper.passthrough(INT)? << 4);
    for record in wrapper.passthrough(BLOCK_CHANGE_ARRAY)? {
        let position = BlockPosition { x: x.wrapping_add(record.x.into()), y: record.y.into(), z: z.wrapping_add(record.z.into()) };
        context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.store(position, record.block)?;
        fill_pot(context, position, record.block)?;
        record.block = old_state(record.block);
    }
    Ok(())
}

/// A pot with what is in it was one block with a block entity
fn is_pot(block: i32) -> bool {
    (5265..=5286).contains(&block)
}

/// `flowerPotSpecialTreatment`: the client only looks at the flower of a pot that is new
fn fill_pot(context: &mut Context<'_>, position: BlockPosition, block: i32) -> Result<(), Error> {
    if !is_pot(block) {
        return Ok(());
    }
    let tag = pot(context, position)?;
    for state in [0, old_state(block)] {
        let mut packet = Wrapper::new(BLOCK_UPDATE);
        packet.write(BLOCK_POSITION1_8, position);
        packet.write(VAR_INT, state);
        context.send_later(packet);
    }
    let mut packet = Wrapper::new(BLOCK_ENTITY_DATA);
    packet.write(BLOCK_POSITION1_8, position);
    packet.write(UNSIGNED_BYTE, 5);
    packet.write(NAMED_COMPOUND_TAG, Some(tag));
    context.send_later(packet);
    Ok(())
}

fn pot(context: &mut Context<'_>, position: BlockPosition) -> Result<Compound, Error> {
    let mut tag = Compound::new();
    tag.put("id", Tag::String("minecraft:flower_pot".into()));
    tag.put("x", Tag::Int(position.x));
    tag.put("y", Tag::Int(position.y));
    tag.put("z", Tag::Int(position.z));
    transform(context, position, &mut tag)?;
    Ok(tag)
}

fn flower(block: i32) -> (&'static str, i32) {
    match block {
        5266..=5271 => ("minecraft:sapling", block - 5266),
        // A fern
        5272 => ("minecraft:tallgrass", 2),
        5273 => ("minecraft:yellow_flower", 0),
        5274..=5282 => ("minecraft:red_flower", block - 5274),
        5283 => ("minecraft:red_mushroom", 0),
        5284 => ("minecraft:brown_mushroom", 0),
        5285 => ("minecraft:deadbush", 0),
        5286 => ("minecraft:cactus", 0),
        _ => ("minecraft:air", 0),
    }
}

/// `BackwardsBlockEntityProvider.transform`, for a block that was kept
// Instead of: BackwardsBlockEntityProvider #fe98fc31
// Instead of: FlowerPotHandler.transform/2 #b9e4fca5
// Instead of: BedHandler.transform/2 #1c057e16
// Instead of: BannerHandler.transform/2 #96d69c05
// Instead of: SkullHandler.transform/2 #7b5fc83a
// Instead of: SpawnerHandler.transform/2 #9b2726c4
// Instead of: PistonHandler.transform/2 #7f24fd2e
// Needs: EntityNameMappings1_12_2.rewrite/1
pub(crate) fn transform(context: &mut Context<'_>, position: BlockPosition, tag: &mut Compound) -> Result<(), Error> {
    let Some(Tag::String(id)) = tag.get("id") else { return Ok(()) };
    let id = id.to_utf8().into_owned();
    let Some(block) = context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.0.get(position).copied() else { return Ok(()) };
    match strip_minecraft_namespace(&id) {
        "flower_pot" => {
            let (name, data) = flower(block);
            tag.put("Item", Tag::String(name.into()));
            tag.put("Data", Tag::Int(data));
        }
        "bed" => {
            tag.put("color", Tag::Int((block - 748) >> 4));
        }
        "banner" => {
            // Colors count from the other end
            match block {
                6854..=7109 => tag.put("Base", Tag::Int(15 - ((block - 6854) >> 4))),
                7110..=7173 => tag.put("Base", Tag::Int(15 - ((block - 7110) >> 2))),
                _ => None,
            };
            for pattern in tag.list_of_mut("Patterns", TagKind::Compound).into_iter().flat_map(java::compounds_mut) {
                if let Some(color) = pattern.get_mut("Color").filter(|it| java::is_number(it)) {
                    *color = Tag::Int(15_i32.wrapping_sub(java::tag_to_int(color)));
                }
            }
        }
        "skull" => {
            let (kind, look) = ((block - 5447).div_euclid(20), (block - 5447) % 20);
            tag.put("SkullType", Tag::Byte(kind as i8));
            // The first four hang on a wall
            if look >= 4 {
                tag.put("Rot", Tag::Byte((look - 4) as i8));
            }
        }
        "mob_spawner" => {
            if let Some(Tag::Compound(data)) = tag.get_mut("SpawnData")
                && let Some(Tag::String(id)) = data.get_mut("id")
            {
                *id = old_entity(&id.to_utf8())?.into();
            }
        }
        "piston" => {
            if let Some(moved) = tag.compound("blockState").and_then(state_text).and_then(|it| piston(&it)) {
                tag.put("blockId", Tag::Int(moved >> 4));
                tag.put("blockData", Tag::Int(moved & 15));
            }
        }
        _ => {}
    }
    Ok(())
}

/// `getDataFromTag`
fn state_text(state: &Compound) -> Option<String> {
    let name = state.text("Name")?;
    let Some(properties) = state.compound("Properties") else { return Some(name) };
    let all: Vec<String> =
        properties.iter().filter_map(|(key, it)| Some(format!("{}={}", key.to_utf8(), it.as_text()?.to_utf8()))).collect();
    Some(format!("{name}[{}]", all.join(",")))
}

// Instead of: BlockItemPacketRewriter1_13.registerPackets/0 LEVEL_CHUNK #1e376eae
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const HANDLED: [&str; 6] = ["flower_pot", "bed", "banner", "skull", "mob_spawner", "piston"];
    let environment = context.world().environment;
    let mut chunk = wrapper.read(chunk_1_13(environment))?;
    for tag in &mut chunk.block_entities {
        let tag = tag.as_mut().ok_or(NULL)?;
        let Some(id) = tag.text("id") else { continue };
        if !HANDLED.contains(&strip_minecraft_namespace(&id)) {
            continue;
        }
        let number = |name| tag.number_tag(name).ok_or(NULL);
        // Blocks of 1.17 can be somewhere else
        let Some(section) = usize::try_from(java::tag_to_int(number("y")?) >> 4).ok().filter(|it| *it <= 15) else { continue };
        let section = chunk.sections.get(section).and_then(Option::as_ref).ok_or(NULL)?;
        let (x, y, z) = (java::tag_to_int(number("x")?), i32::from(java::tag_to_short(number("y")?)), java::tag_to_int(number("z")?));
        let position = BlockPosition { x, y, z };
        let block = section.blocks.id(((y & 0xF) << 8 | (z & 0xF) << 4 | x & 0xF) as usize)?;
        context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.store(position, block)?;
        transform(context, position, tag)?;
    }

    let (x, z) = (chunk.x << 4, chunk.z << 4);
    for (y, section) in (0..).zip(&mut chunk.sections) {
        let Some(section) = section else { continue };
        for place in section.blocks.places_of(BLOCKS_PER_SECTION, is_pot) {
            let [in_x, in_y, in_z] = [place & 0xF, place >> 8, place >> 4 & 0xF].map(|it| it as i32);
            let position = BlockPosition { x: x.wrapping_add(in_x), y: in_y + (y << 4), z: z.wrapping_add(in_z) };
            context.storage::<ProtocolStorables1_13>()?.backwards_block_storage.store(position, section.blocks.id(place)?)?;
            chunk.block_entities.push(Some(pot(context, position)?));
        }
        section.blocks.set_ids(old_state);
    }

    for biome in chunk.biomes.iter_mut().flatten() {
        *biome = match *biome {
            // The outer end
            40..=43 => 9,
            // Deep oceans
            47..=49 => 24,
            50 => 10,
            // Oceans of other temperatures
            44..=46 => 0,
            it => it,
        };
    }
    wrapper.write(chunk_1_9_3(environment), chunk);
    Ok(())
}
