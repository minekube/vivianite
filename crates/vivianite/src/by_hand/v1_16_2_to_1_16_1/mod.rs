//! Blocks of a whole chunk, heads that a client keeps by what they look like, and the old numbers of biomes

use crate::chunk::old::OldChunk;
use crate::data::tables;
use crate::generated::v1_16_2_to_1_16_1::RULES;
use crate::java::{Hash, Map, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag, TagKind};
use crate::types::{BLOCK_CHANGE_ARRAY, BOOLEAN, BlockChange, BlockChange1_8, INT, LONG, VAR_LONG_BLOCK_CHANGE_ARRAY};
use crate::{Context, Error, ErrorKind, Wrapper};

/// The old number of each biome that a server has, for clients before 1.16. There can't be more than a login has room for.
// Instead of: BiomeStorage #014666dd
#[derive(Debug, Clone, Default)]
pub(crate) struct BiomeStorage {
    pub(crate) modern_to_legacy_biomes: Map<i32, i32>,
}

impl BiomeStorage {
    /// -1 for one that isn't known
    #[allow(dead_code)] // The step to 1.15.2 needs it
    pub(crate) fn legacy(&self, biome: i32) -> i32 {
        self.modern_to_legacy_biomes.get(&biome).copied().unwrap_or(-1)
    }
}

// Instead of: BiomeMappings1_16_1.toLegacyBiome/1 #bd3fbb0e
pub(crate) fn to_legacy_biome(name: &str) -> Result<i32, Error> {
    const PLAINS: i32 = 1;
    Ok(tables::LEGACY_BIOMES.get(strip_minecraft_namespace(name)).unwrap_or(PLAINS))
}

// Instead of: BlockItemPacketRewriter1_16_2.registerPackets/0 LEVEL_CHUNK #f3a577df
pub(crate) fn chunk(_: &mut Context<'_>, chunk: &mut OldChunk) -> Result<(), Error> {
    chunk.ignores_old_light = true;
    chunk.block_entities.iter_mut().flatten().try_for_each(handle_block_entity)
}

// Instead of: BlockItemPacketRewriter1_16_2.handleBlockEntity/1 #74f937cc
pub(crate) fn handle_block_entity(tag: &mut Compound) -> Result<(), Error> {
    let is_head = tag.text("id").is_some_and(|it| strip_minecraft_namespace(&it) == "skull");
    if is_head { add_hash_as_id(tag) } else { Ok(()) }
}

/// `getValue().hashCode()`. It is always a text, and anything else only has to get some number, too. What is in arrays, lists and compounds isn't
/// looked at: for most of them Java takes the place in memory (decision 98).
fn hash_of(value: &Tag) -> i32 {
    let of_bits = |bits: u64| (bits ^ bits >> 32) as i32;
    match value {
        Tag::String(it) => it.to_utf8().into_owned().hash().cast_signed(),
        Tag::Byte(it) => (*it).into(),
        Tag::Short(it) => (*it).into(),
        Tag::Int(it) => *it,
        Tag::Long(it) => of_bits(it.cast_unsigned()),
        Tag::Float(it) => if it.is_nan() { f32::NAN } else { *it }.to_bits().cast_signed(),
        Tag::Double(it) => of_bits(if it.is_nan() { f64::NAN } else { *it }.to_bits()),
        Tag::List(_) => 1,
        Tag::Compound(_) | Tag::ByteArray(_) | Tag::IntArray(_) | Tag::LongArray(_) => 0,
    }
}

/// Clients keep how a player looks by the id, which isn't always the one of a player (MC-68487)
// Instead of: BlockItemPacketRewriter1_16_2.addValueHashAsId/1 #5260175b
pub(crate) fn add_hash_as_id(tag: &mut Compound) -> Result<(), Error> {
    let Some(owner) = tag.compound_mut("SkullOwner").filter(|it| it.contains("Id")) else { return Ok(()) };
    let textures = owner.compound("Properties").and_then(|it| it.list_of("textures", TagKind::Compound));
    let Some(Tag::Compound(first)) = textures.and_then(|it| it.tags().first()) else { return Ok(()) };
    let hash = hash_of(first.get("Value").ok_or(NULL)?);
    owner.put("Id", Tag::IntArray(vec![hash, 0, 0, 0].into()));
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_16_2.registerPackets/0 SECTION_BLOCKS_UPDATE #969daa15
pub(crate) fn change_blocks(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let position = wrapper.read(LONG)?;
    wrapper.read(BOOLEAN)?; // Whether the light stays as it is
    wrapper.write(INT, (position >> 42) as i32);
    wrapper.write(INT, (position << 22 >> 42) as i32);
    let section = (position << 44 >> 44) as i32;
    let change = |it: BlockChange| {
        // One that is above the world gets into the place of x and z, as in Java
        let y = section.wrapping_shl(4).wrapping_add(i32::from(it.position & 0xF)) as i16;
        BlockChange1_8 { position: (it.position & 0xFF0) << 4 | y.cast_unsigned(), block: RULES.new_block_state(it.block) }
    };
    let changes = wrapper.read(VAR_LONG_BLOCK_CHANGE_ARRAY)?;
    if section < 0 && !changes.is_empty() {
        return Err(ErrorKind::Malformed("a block below the world").into());
    }
    wrapper.write(BLOCK_CHANGE_ARRAY, changes.into_iter().map(change).collect());
    Ok(())
}
