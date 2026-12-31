//! Chunks, whose light came in a packet of its own until 1.17.1

use std::sync::Arc;

use super::v1_17_1_to_1_18::chunks::{BLOCK_ENTITIES, OLD_IDS, SPAWNER, sizes};
use crate::chunk::old::{OldChunk, chunk_1_17, mask_of};
use crate::chunk::{BlockEntity, QUARTS_PER_SECTION, Section};
use crate::generated::v1_18_to_1_17_1::RULES;
use crate::java::{self, NULL, Tags};
use crate::nbt::{Compound, Tag};
use crate::packets::clientbound_play_1_17_1::LIGHT_UPDATE;
use crate::types::{
    BLOCK_POSITION1_14, BOOLEAN, BYTE_ARRAY_PRIMITIVE, LONG_ARRAY_PRIMITIVE, NAMED_COMPOUND_TAG, Named, UNSIGNED_BYTE, VAR_INT,
};
use crate::{Context, Error, Wrapper};

/// Which kind of block entity the packet about a single one says until 1.17.1
fn old_id(id: i32) -> Result<Option<i16>, Error> {
    // Java looks one place beyond the end of its table
    java::check(id != OLD_IDS.iter().max().map_or(0, |it| it + 1))?;
    Ok(OLD_IDS.iter().position(|it| *it == id && id != -1).map(|it| it as i16))
}

fn name(id: i32) -> Option<&'static str> {
    usize::try_from(id).ok().and_then(|it| BLOCK_ENTITIES.get(it)).copied()
}

/// Until 1.17.1 a tag says itself what and where it is
fn complete(tag: &mut Compound, name: &str, (x, y, z): (i32, i32, i32), is_name_first: bool) {
    let name = Tag::String(format!("minecraft:{name}").into());
    if is_name_first {
        tag.put("id", name.clone());
    }
    tag.put("x", Tag::Int(x));
    tag.put("y", Tag::Int(y));
    tag.put("z", Tag::Int(z));
    if !is_name_first {
        tag.put("id", name);
    }
}

fn change_spawner(of_type: i32, tag: &mut Compound) {
    if of_type == SPAWNER
        && let Some(entity) = tag.compound("SpawnData").and_then(|it| it.compound("entity")).cloned()
    {
        tag.put("SpawnData", Tag::Compound(entity));
    }
}

// Instead of: BlockItemPacketRewriter1_18.registerPackets/0 BLOCK_ENTITY_DATA #6e6736d9
pub(crate) fn block_entity_data(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let at = *wrapper.passthrough(BLOCK_POSITION1_14)?;
    let id = wrapper.read(VAR_INT)?;
    let tag = wrapper.read(NAMED_COMPOUND_TAG)?;
    let (Some(old), Some(name)) = (old_id(id)?, name(id)) else {
        wrapper.cancel();
        return Ok(());
    };
    // Without a tag there is nothing else to say about it
    let mut tag = tag.unwrap_or_default();
    complete(&mut tag, name, (at.x, at.y, at.z), true);
    change_spawner(id, &mut tag);
    wrapper.write(UNSIGNED_BYTE, old);
    wrapper.write(NAMED_COMPOUND_TAG, Some(tag));
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_18.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #dbd1ad2b
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let states = RULES.data().block_states.as_ref().ok_or(NULL)?.ids.mapped_size;
    let before = sizes(context, states)?;
    let chunk = wrapper.read(&Arc::new(Named::new("chunk", before)))?;
    let mut biomes = Vec::with_capacity(before.sections * QUARTS_PER_SECTION);
    let mut sections = Vec::with_capacity(before.sections);
    for section in chunk.sections {
        for place in 0..QUARTS_PER_SECTION {
            biomes.push(section.biomes.id(place)?);
        }
        sections.push(Some(section).filter(|it: &Section| it.filled != 0));
    }
    let (x, z) = (chunk.x, chunk.z);
    let entity = |it: BlockEntity| {
        let name = name(it.of_type)?;
        let mut tag = it.tag.unwrap_or_default();
        change_spawner(it.of_type, &mut tag);
        let place = i32::from(it.xz.cast_unsigned());
        complete(&mut tag, name, ((x << 4).wrapping_add(place >> 4), it.y.into(), (z << 4).wrapping_add(place & 15)), false);
        Some(Some(tag))
    };
    let mask = mask_of(sections.iter().map(Option::is_some));
    let block_entities = chunk.block_entities.into_iter().filter_map(entity).collect();
    let old = OldChunk {
        x,
        z,
        ignores_old_light: false,
        mask,
        height_tag: chunk.height_tag,
        biomes: Some(biomes),
        sections,
        light: Vec::new(),
        block_entities,
    };
    wrapper.write(&chunk_1_17(before.sections), old);

    let mut light = Wrapper::new(LIGHT_UPDATE);
    light.write(VAR_INT, x);
    light.write(VAR_INT, z);
    light.write(BOOLEAN, wrapper.read(BOOLEAN)?);
    for _ in 0..4 {
        light.write(LONG_ARRAY_PRIMITIVE, wrapper.read(LONG_ARRAY_PRIMITIVE)?);
    }
    // From the sky, then from blocks
    for _ in 0..2 {
        let parts = wrapper.read(VAR_INT)?;
        light.write(VAR_INT, parts);
        for _ in 0..parts {
            light.write(BYTE_ARRAY_PRIMITIVE, wrapper.read(BYTE_ARRAY_PRIMITIVE)?);
        }
    }
    context.send(light)
}
