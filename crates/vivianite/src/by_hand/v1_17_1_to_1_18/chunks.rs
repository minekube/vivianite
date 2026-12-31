use std::sync::Arc;

use super::light;
use crate::chunk::old::{ChunkType1_17, OldChunk};
use crate::chunk::{BlockEntity, CHUNK_1_18, Chunk, ChunkType, Palette, QUARTS_PER_SECTION, Section, ceil_log2};
use crate::generated::v1_17_1_to_1_18::RULES;
use crate::java::{NULL, Tags, tag_to_int, tag_to_short};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag};
use crate::types::{BLOCK_POSITION1_14, NAMED_COMPOUND_TAG, Named, UNSIGNED_BYTE, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};

/// The names of all kinds of block entities of 1.18. Their places are their ids, which weren't in packets before.
// Instead of: BlockEntities1_18.blockEntityIds/0 #dcbe9639
pub(crate) const BLOCK_ENTITIES: [&str; 34] = [
    "furnace",
    "chest",
    "trapped_chest",
    "ender_chest",
    "jukebox",
    "dispenser",
    "dropper",
    "sign",
    "mob_spawner",
    "piston",
    "brewing_stand",
    "enchanting_table",
    "end_portal",
    "beacon",
    "skull",
    "daylight_detector",
    "hopper",
    "comparator",
    "banner",
    "structure_block",
    "end_gateway",
    "command_block",
    "shulker_box",
    "bed",
    "conduit",
    "barrel",
    "smoker",
    "blast_furnace",
    "lectern",
    "bell",
    "jigsaw",
    "campfire",
    "beehive",
    "sculk_sensor",
];

pub(crate) const SPAWNER: i32 = 8;

/// What a packet about a single block had instead of the kind of its entity until 1.17.1, for those that have such a packet
pub(crate) const OLD_IDS: [i32; 14] = [-1, SPAWNER, 21, 13, 14, 24, 18, 19, 20, 7, 22, 23, 30, 31];

// Instead of: WorldPacketRewriter1_18.register/1 BLOCK_ENTITY_DATA #08158f37
pub(crate) fn block_entity_data(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(BLOCK_POSITION1_14)?;
    let id = wrapper.read(UNSIGNED_BYTE)?;
    let id = usize::try_from(id).ok().and_then(|it| OLD_IDS.get(it)).copied().unwrap_or(-1);
    wrapper.write(VAR_INT, id);
    let tag = wrapper.passthrough(NAMED_COMPOUND_TAG)?;
    if id == SPAWNER {
        change_spawner(tag.as_mut().ok_or(NULL)?);
    }
    Ok(())
}

/// Since 1.18 an entity isn't all that a spawner says about it
fn change_spawner(tag: &mut Compound) {
    if let Some(entity) = tag.compound("SpawnData").cloned() {
        let mut data = Compound::new();
        data.put("entity", Tag::Compound(entity));
        tag.put("SpawnData", Tag::Compound(data));
    }
}

/// How many sections the world of a player has, and how many bits an id of a block and of a biome take
pub(crate) fn sizes(context: &mut Context<'_>, states: u32) -> Result<ChunkType, Error> {
    let world = context.world();
    let sections = usize::try_from(world.sections).ok().filter(|it| *it > 0).ok_or(ErrorKind::Malformed("a chunk without a world"))?;
    let block_bits = ceil_log2(i32::try_from(states).unwrap_or(i32::MAX));
    Ok(ChunkType { format: CHUNK_1_18, sections, block_bits, biome_bits: ceil_log2(world.biomes) })
}

/// Its sections all have to be there now, with their biomes, and its light belongs to it
// Instead of: WorldPacketRewriter1_18.register/1 LEVEL_CHUNK #77845077
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let states = RULES.data().block_states.as_ref().ok_or(NULL)?.ids.mapped_size;
    let after = sizes(context, states)?;
    let sections = after.sections;
    let old = wrapper.read(&Arc::new(Named::new("chunk", ChunkType1_17 { sections })))?;
    let OldChunk { x, z, height_tag, biomes, .. } = old;
    let mut block_entities = Vec::with_capacity(old.block_entities.len());
    for tag in old.block_entities {
        block_entities.extend(block_entity(tag.ok_or(NULL)?));
    }
    let fill = |(section, biomes): (Option<Section>, &[i32])| Section {
        // A biome that isn't valid is -1
        biomes: Palette::of(biomes.iter().map(|it| if *it == -1 { 0 } else { *it })),
        ..section.unwrap_or_else(|| Section { filled: 0, fluids: 0, blocks: Palette::single(0), biomes: Palette::empty() })
    };
    let biomes = biomes.get(..sections * QUARTS_PER_SECTION).ok_or(ErrorKind::Malformed("the biomes of a chunk"))?;
    let sections = old.sections.into_iter().zip(biomes.chunks(QUARTS_PER_SECTION)).map(fill).collect();
    let chunk = Chunk { x, z, heightmaps: Vec::new(), height_tag, sections, block_entities };
    wrapper.write(&Arc::new(Named::new("chunk", after)), chunk);
    match light::storage(context)?.load(x, z)? {
        Some(light) => light.write(wrapper)?,
        None => light::write_none(wrapper, after.sections),
    }
    Ok(())
}

/// `None` if it doesn't say what or where it is
fn block_entity(mut tag: Compound) -> Option<BlockEntity> {
    let (x, z) = (tag_to_int(tag.number_tag("x")?), tag_to_int(tag.number_tag("z")?));
    let y = tag_to_short(tag.number_tag("y")?);
    let name = tag.text("id")?;
    let place = BLOCK_ENTITIES.iter().position(|it| *it == strip_minecraft_namespace(&name));
    let of_type = place.map_or(-1, |it| it as i32);
    if of_type == SPAWNER {
        change_spawner(&mut tag);
    }
    Some(BlockEntity { xz: ((x & 15) << 4 | z & 15) as i8, y, of_type, tag: Some(tag) })
}
