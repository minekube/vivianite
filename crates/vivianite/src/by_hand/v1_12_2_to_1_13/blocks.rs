//! Blocks whose look was in their block entity, and those that the client doesn't connect anymore. Whoever changes one gets the others as well.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/storage/BlockStorage.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/BlockEntityProvider.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/blockentities/BannerHandler.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/blockentities/BedHandler.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/blockentities/CommandBlockHandler.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/blockentities/FlowerPotHandler.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/blockentities/SkullHandler.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/blockentities/SpawnerHandler.java

use super::connections::{BlockConnectionStorage, connects, place_of};
use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::{OldChunk, chunk_1_9_3, chunk_1_13};
use crate::generated::v1_12_2_to_1_13::RULES;
use crate::generated::v1_12_2_to_1_13::entity_name_mappings1_13::rewrite as new_entity;
use crate::generated::v1_12_2_to_1_13::protocol_storables1_13::ProtocolStorables1_13;
use crate::generated::v1_12_2_to_1_13::world_packet_rewriter1_13::to_new_id;
use crate::java::{self, NULL, Tags as _, namespaced};
use crate::json::Json;
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag, TagKind};
use crate::packet::Direction::Clientbound;
use crate::packets::clientbound_play_1_13::{BLOCK_UPDATE, CHUNK_BLOCKS_UPDATE};
use crate::rewriter::block_storage::Blocks;
use crate::rewriter::text;
use crate::text::convert::legacy_to_json_text;
use crate::types::{BLOCK_CHANGE_ARRAY, BLOCK_POSITION1_8, BYTE, BlockPosition, FLOAT, INT, NAMED_COMPOUND_TAG, UNSIGNED_BYTE, VAR_INT};
use crate::{Context, Error, ErrorKind, ProtocolVersion, Wrapper};

/// The blocks whose look the server says in a block entity: what they are without it, and what they are with it
// Instead of: BlockStorage #4efd17b4
#[derive(Debug, Clone, Default)]
pub(crate) struct BlockStorage(Blocks<(i32, Option<i32>)>);

impl BlockStorage {
    /// Pots, red beds, white banners and those on walls, and skulls
    fn is_welcome(block: i32) -> bool {
        matches!(block, 5266 | 972..=987 | 6854..=6873 | 7110..=7113 | 5447..=5451)
    }

    /// `checkStorage`: what a block is that the server says without its block entity
    fn check(&mut self, position: BlockPosition, block: i32) -> Result<i32, Error> {
        match self.0.get(position) {
            Some(&(original, replacement)) if original == block => return Ok(replacement.unwrap_or(block)),
            _ => self.store(position, block)?,
        }
        Ok(block)
    }

    fn store(&mut self, position: BlockPosition, block: i32) -> Result<(), Error> {
        if Self::is_welcome(block) {
            self.0.put(position, (block, None))
        } else {
            self.0.remove(position);
            Ok(())
        }
    }

    fn replace(&mut self, position: BlockPosition, block: i32) {
        if let Some(it) = self.0.get_mut(position) {
            it.1 = Some(block).filter(|it| *it != -1);
        }
    }

    fn original(&self, position: BlockPosition) -> Option<i32> {
        self.0.get(position).map(|it| it.0)
    }
}

// Instead of: BlockStorage.clear/0 #2fcdb2eb
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ProtocolStorables1_13>()?.block_storage.0.clear();
    Ok(())
}

/// Java asks for the version of the server, and compares it with 1.8 and 1.12
fn server(context: &Context<'_>) -> ProtocolVersion {
    context.route().server()
}

// Instead of: ConnectionData.clearBlockStorage/1 #6dec8e34
pub(crate) fn clear_connections(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<BlockConnectionStorage>()?.clear();
    Ok(())
}

// Instead of: ConnectionData.markModified/2 #ba87c4e5
pub(crate) fn mark_modified(context: &mut Context<'_>, position: BlockPosition) -> Result<(), Error> {
    context.storage::<BlockConnectionStorage>()?.mark_modified(position);
    Ok(())
}

/// `ConnectionData.update`
fn update_around(context: &mut Context<'_>, position: BlockPosition) -> Result<(), Error> {
    let server = server(context);
    for (position, block) in context.storage::<BlockConnectionStorage>()?.update(server, position)?.into_iter().flatten() {
        send_block(context, position, block)?;
    }
    Ok(())
}

fn send_block(context: &mut Context<'_>, position: BlockPosition, block: i32) -> Result<(), Error> {
    let mut packet = Wrapper::new(BLOCK_UPDATE);
    packet.write(BLOCK_POSITION1_8, position);
    packet.write(VAR_INT, block);
    context.send(packet)
}

// Instead of: WorldPacketRewriter1_13.register/1 BLOCK_UPDATE #42cc718d
pub(crate) fn block_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    let mut block = to_new_id(wrapper.read(VAR_INT)?)?;
    let server = server(context);
    let connections = context.storage::<BlockConnectionStorage>()?;
    if connects(block) {
        block = connections.connect(server, position, block);
    }
    connections.update_block_storage(position, block)?;
    let block = context.storage::<ProtocolStorables1_13>()?.block_storage.check(position, block)?;
    wrapper.write(VAR_INT, block);
    context.send_now(wrapper, Clientbound)?;
    update_around(context, position)
}

// Instead of: WorldPacketRewriter1_13.register/1 CHUNK_BLOCKS_UPDATE #e6bc3bee
pub(crate) fn blocks_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (x, z) = (*wrapper.passthrough(INT)? << 4, *wrapper.passthrough(INT)? << 4);
    let server = server(context);
    let records = wrapper.passthrough(BLOCK_CHANGE_ARRAY)?;
    let mut positions = Vec::with_capacity(records.len());
    for record in &mut *records {
        let position = BlockPosition { x: x.wrapping_add(record.x.into()), y: record.y.into(), z: z.wrapping_add(record.z.into()) };
        positions.push(position);
        let block = to_new_id(record.block)?;
        record.block = context.storage::<ProtocolStorables1_13>()?.block_storage.check(position, block)?;
        context.storage::<BlockConnectionStorage>()?.update_block_storage(position, block)?;
    }
    let connections = context.storage::<BlockConnectionStorage>()?;
    for (record, position) in records.iter_mut().zip(&positions) {
        if connects(record.block) {
            record.block = connections.connect(server, *position, record.block);
            connections.update_block_storage(*position, record.block)?;
        }
    }
    context.send_now(wrapper, Clientbound)?;
    positions.into_iter().try_for_each(|it| update_around(context, it))
}

// Instead of: WorldPacketRewriter1_13.register/1 EXPLODE #e351e55e
pub(crate) fn explode(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut middle = [0; 3];
    for it in &mut middle {
        *it = f64::from(*wrapper.passthrough(FLOAT)?).floor() as i32;
    }
    wrapper.passthrough(FLOAT)?; // Radius
    let count = *wrapper.passthrough(INT)?;
    let mut positions = Vec::new();
    if count < 0 {
        return Err(ErrorKind::Malformed("a negative number of blocks").into());
    }
    for _ in 0..count {
        let mut at = middle;
        for it in &mut at {
            *it = it.wrapping_add(i32::from(*wrapper.passthrough(BYTE)?));
        }
        let position = BlockPosition { x: at[0], y: i32::from(at[1] as i16), z: at[2] };
        positions.push(position);
        context.storage::<BlockConnectionStorage>()?.update_block_storage(position, 0)?;
    }
    context.send_now(wrapper, Clientbound)?;
    positions.into_iter().try_for_each(|it| update_around(context, it))
}

// Instead of: WorldPacketRewriter1_13.register/1 FORGET_LEVEL_CHUNK #bb5e657e
pub(crate) fn forget_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (x, z) = (*wrapper.passthrough(INT)?, *wrapper.passthrough(INT)?);
    context.storage::<ProtocolStorables1_13>()?.block_storage.0.remove_chunk(x, z);
    context.storage::<BlockConnectionStorage>()?.unload_chunk(x, z);
    Ok(())
}

// Instead of: WorldPacketRewriter1_13.register/1 BLOCK_ENTITY_DATA #32d6adf4
pub(crate) fn block_entity(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    let action = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let tag = wrapper.passthrough(NAMED_COMPOUND_TAG)?.as_mut().ok_or(NULL)?;
    if let Some(block) = block_of_entity(context, tag)? {
        send_block(context, position, block)?;
        context.storage::<ProtocolStorables1_13>()?.block_storage.replace(position, block);
    }
    // The flower in a pot isn't one anymore
    if action == 5 {
        wrapper.cancel();
    }
    Ok(())
}

// Needs: EntityNameMappings1_13.rewrite/1

fn number<'a>(tag: &'a Compound, name: &str) -> Option<&'a Tag> {
    tag.get(name).filter(|it| java::is_number(it))
}

fn position_of(tag: &Compound) -> Result<BlockPosition, Error> {
    let at = |name| number(tag, name).ok_or(NULL);
    Ok(BlockPosition { x: java::tag_to_int(at("x")?), y: java::tag_to_short(at("y")?).into(), z: java::tag_to_int(at("z")?) })
}

fn name_to_json(tag: &mut Compound) -> Result<(), Error> {
    if let Some(Tag::String(name)) = tag.get_mut("CustomName") {
        *name = legacy_to_json_text(name, false)?;
    }
    Ok(())
}

// Instead of: FlowerPotHandler.transform/2 #43f55f9a
// Instead of: BedHandler.transform/2 #2f982a03
// Instead of: BannerHandler.transform/2 #37a67573
// Instead of: SkullHandler.transform/2 #0861e9e5
// Instead of: SpawnerHandler.transform/2 #dded9e72
// Instead of: CommandBlockHandler.transform/2 #38b95942
/// `BlockEntityProvider.transform`: changes a block entity, and says which block it makes of the one where it is
pub(crate) fn block_of_entity(context: &mut Context<'_>, tag: &mut Compound) -> Result<Option<i32>, Error> {
    let Some(Tag::String(id)) = tag.get("id") else { return Ok(None) };
    let id = id.to_utf8().into_owned();
    let mut original = |tag: &Compound| {
        let position = position_of(tag)?;
        Ok::<_, Error>(context.storage::<ProtocolStorables1_13>()?.block_storage.original(position))
    };
    let of_number = |tag: &Compound, name: &str| number(tag, name).map_or(0, java::tag_to_int);
    Ok(match id.as_str() {
        "minecraft:flower_pot" => Some(flower_pot(tag)),
        // From the first red one to the first one at all
        "minecraft:bed" => original(tag)?.map(|it| (it - 972 + 748).wrapping_add(of_number(tag, "color").wrapping_mul(16))),
        "minecraft:banner" => {
            let Some(block) = original(tag)? else { return Ok(None) };
            let color = 15_i32.wrapping_sub(of_number(tag, "Base"));
            invert_patterns(tag);
            name_to_json(tag)?;
            Some(match block {
                6854..=7109 => block.wrapping_add(color.wrapping_mul(16)),
                7110..=7173 => block.wrapping_add(color.wrapping_mul(4)),
                _ => block,
            })
        }
        "minecraft:skull" => original(tag)?
            .filter(|it| (5447..=5566).contains(it))
            .map(|it| it.wrapping_add(of_number(tag, "Rot") & 0xF).wrapping_add(of_number(tag, "SkullType").wrapping_mul(20))),
        "minecraft:mob_spawner" => {
            if let Some(Tag::Compound(data)) = tag.get_mut("SpawnData")
                && let Some(Tag::String(id)) = data.get_mut("id")
            {
                *id = new_entity(&id.to_utf8())?.into();
            }
            None
        }
        "minecraft:command_block" => {
            name_to_json(tag)?;
            if let Some(Tag::String(output)) = tag.get_mut("LastOutput") {
                let mut json = Json::parse_text(output)?;
                text::process_text(RULES, context, Some(&mut json))?;
                *output = json.to_text();
            }
            None
        }
        "minecraft:chest"
        | "minecraft:dispenser"
        | "minecraft:dropper"
        | "minecraft:enchanting_table"
        | "minecraft:furnace"
        | "minecraft:hopper"
        | "minecraft:shulker_box" => {
            name_to_json(tag)?;
            None
        }
        _ => None,
    }
    // Java says so if there is nothing to change
    .filter(|it| *it != -1))
}

/// Colors count from the other end since 1.13
fn invert_patterns(tag: &mut Compound) {
    for pattern in tag.list_of_mut("Patterns", TagKind::Compound).into_iter().flat_map(java::compounds_mut) {
        if let Some(color) = pattern.get_mut("Color").filter(|it| java::is_number(it)) {
            *color = Tag::Int(15_i32.wrapping_sub(java::tag_to_int(color)));
        }
    }
}

fn flower_pot(tag: &Compound) -> i32 {
    // What can stand in it: its name, its number, the first of its blocks and how many of them there are
    const FLOWERS: [(&str, i8, i32, i8); 10] = [
        ("air", 0, 5265, 1),
        ("sapling", 6, 5266, 6),
        ("yellow_flower", 37, 5273, 1),
        ("red_flower", 38, 5274, 9),
        ("red_mushroom", 40, 5283, 1),
        ("brown_mushroom", 39, 5284, 1),
        ("deadbush", 32, 5285, 1),
        ("cactus", 81, 5286, 1),
        ("tallgrass", 31, 5272, 0),
        ("", 0, 5265, 1),
    ];
    let item = match tag.get("Item") {
        Some(Tag::String(name)) => {
            let name = name.to_utf8();
            FLOWERS.iter().find(|it| it.0 == strip_minecraft_namespace(&name)).map_or(0, |it| it.1)
        }
        Some(number) if java::is_number(number) => java::tag_to_byte(number),
        _ => 0,
    };
    let data = number(tag, "Data").map_or(0, java::tag_to_byte);
    match FLOWERS.iter().find(|it| it.1 == item) {
        // Only a fern
        Some((_, 31, fern, _)) if data == 2 => *fern,
        Some((_, _, first, kinds)) if (0..*kinds).contains(&data) => first + i32::from(data),
        Some((_, _, first, 1..)) => *first,
        _ => 5265,
    }
}

/// Whether the client knows it
fn is_biome(id: i32) -> bool {
    matches!(id, 0..=49 | 127 | 129..=134 | 140 | 149 | 151 | 155..=158 | 160..=167)
}

// Instead of: WorldPacketRewriter1_13.register/1 LEVEL_CHUNK #9a006ce7
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let mut chunk = wrapper.read(chunk_1_9_3(environment))?;
    store(context, &mut chunk)?;
    for biome in chunk.biomes.iter_mut().flatten().filter(|it| !is_biome(**it)) {
        *biome = 1;
    }
    replace_entities(context, &mut chunk)?;

    let server = server(context);
    let connections = context.storage::<BlockConnectionStorage>()?;
    connections.connect_blocks(server, &mut chunk)?;
    connections.store_blocks(&chunk)?;
    let (x, z) = (chunk.x, chunk.z);
    // Java has given the chunk away by the time it looks, and 1.18 puts empty sections where a whole chunk has none
    let is_filled = chunk.biomes.is_some() && context.route().client() >= ProtocolVersion::V1_18;
    let sections: Vec<i32> = (0..).zip(&chunk.sections).filter(|it| is_filled || it.1.is_some()).map(|it| it.0).collect();
    wrapper.write(chunk_1_13(environment), chunk);
    context.send_now(wrapper, Clientbound)?;
    for section in sections {
        for update in context.storage::<BlockConnectionStorage>()?.update_neighbours(server, x, z, section)? {
            let mut packet = Wrapper::new(CHUNK_BLOCKS_UPDATE);
            packet.write(INT, update.chunk_x);
            packet.write(INT, update.chunk_z);
            packet.write(BLOCK_CHANGE_ARRAY, update.records);
            context.send(packet)?;
        }
    }
    Ok(())
}

/// Gives the blocks their new ids, and remembers those that something is asked about later
fn store(context: &mut Context<'_>, chunk: &mut OldChunk) -> Result<(), Error> {
    let (x, z) = (chunk.x << 4, chunk.z << 4);
    let is_whole = chunk.biomes.is_some();
    for (y, section) in (0..).zip(&mut chunk.sections) {
        let Some(section) = section else { continue };
        section.blocks.try_set_ids(to_new_id)?;
        let blocks = &section.blocks;
        let storage = &mut context.storage::<ProtocolStorables1_13>()?.block_storage;
        // The blocks of a whole chunk that isn't new stay, as in Java
        if !is_whole {
            storage.0.remove_section(chunk.x, y, chunk.z);
        }
        for place in blocks.places_of(BLOCKS_PER_SECTION, BlockStorage::is_welcome) {
            let [in_x, in_y, in_z] = [place & 0xF, place >> 8, place >> 4 & 0xF].map(|it| it as i32);
            let position = BlockPosition { x: x.wrapping_add(in_x), y: in_y + (y << 4), z: z.wrapping_add(in_z) };
            storage.store(position, blocks.id(place)?)?;
        }
    }
    Ok(())
}

/// Until 1.12.2 the block entities of both chests have the same name
fn is_trapped_chest(chunk: &OldChunk, tag: &Compound) -> Result<bool, Error> {
    let at = |name| number(tag, name).map(java::tag_to_int);
    let (Some(x), Some(y), Some(z)) = (at("x"), at("y"), at("z")) else { return Ok(false) };
    if (x >> 4, z >> 4) != (chunk.x, chunk.z) {
        return Ok(false);
    }
    let Some(section) = chunk.sections.get((y as u32 >> 4) as usize).and_then(Option::as_ref) else { return Ok(false) };
    let state = section.blocks.id(place_of(BlockPosition { x, y, z }))?;
    Ok((5579..=5602).contains(&state))
}

fn replace_entities(context: &mut Context<'_>, chunk: &mut OldChunk) -> Result<(), Error> {
    let mut entities = Vec::with_capacity(chunk.block_entities.len());
    for entity in std::mem::take(&mut chunk.block_entities) {
        let mut tag = entity.ok_or(NULL)?;
        if let Some(block) = block_of_entity(context, &mut tag)? {
            let position = position_of(&tag)?;
            context.storage::<ProtocolStorables1_13>()?.block_storage.replace(position, block);
            let section = usize::try_from(position.y >> 4).ok().and_then(|it| chunk.sections.get_mut(it)?.as_mut()).ok_or(NULL)?;
            section.blocks.set(BLOCKS_PER_SECTION, place_of(position), block)?;
        }
        // These two are only blocks now
        let id = if let Some(Tag::String(id)) = tag.get("id") { Some(namespaced(&id.to_utf8())) } else { None };
        match id.as_deref() {
            Some("minecraft:noteblock" | "minecraft:flower_pot") => continue,
            Some("minecraft:chest") if is_trapped_chest(chunk, &tag)? => drop(tag.put("id", Tag::String("minecraft:trapped_chest".into()))),
            _ => {}
        }
        entities.push(Some(tag));
    }
    chunk.block_entities = entities;
    Ok(())
}
