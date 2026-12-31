// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/BlockRewriter.java

use super::{Rules, changes_ids, nbt, text};
use crate::chunk::old::{OldChunk, OldChunkType};
use crate::chunk::{BLOCKS_PER_SECTION, BlockEntity, Chunk, ChunkFormat, ChunkType, ceil_log2};
use crate::nbt::Compound;
use crate::protocol::Registry;
use crate::types::{
    BLOCK_POSITION1_8, BLOCK_POSITION1_14, BlockPosition, INT, LONG, NAMED_COMPOUND_TAG, TRUSTED_COMPOUND_TAG, UNSIGNED_BYTE, VAR_INT,
    VAR_LONG_BLOCK_CHANGE_ARRAY,
};
use crate::types::{Named, Type};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};
use std::sync::Arc;

/// Either of the two ways to write the place of a block
trait Position: Type<Value = BlockPosition> + Send + Sync + 'static {}

impl<T: Type<Value = BlockPosition> + Send + Sync + 'static> Position for T {}

const RECORD_PLAYS: i32 = 1010;
const BLOCK_BREAKS: i32 = 2001;

pub(crate) fn register_block_event(registry: &mut Registry, rules: Rules, packet: PacketType) {
    block_event(registry, rules, packet, BLOCK_POSITION1_14);
}

/// Of a rewriter that `BlockRewriter.legacy` makes
pub(crate) fn register_block_event_1_8(registry: &mut Registry, rules: Rules, packet: PacketType) {
    block_event(registry, rules, packet, BLOCK_POSITION1_8);
}

fn block_event(registry: &mut Registry, rules: Rules, packet: PacketType, position: &'static Named<impl Position>) {
    if !changes_ids(&rules.data().blocks) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(position)?;
        wrapper.passthrough(UNSIGNED_BYTE)?; // Action
        wrapper.passthrough(UNSIGNED_BYTE)?; // Its parameter
        let block = wrapper.passthrough(VAR_INT)?;
        match rules.new_block(*block) {
            Some(new) => *block = new,
            None => wrapper.cancel(),
        }
        Ok(())
    });
}

pub(crate) fn register_block_update(registry: &mut Registry, rules: Rules, packet: PacketType) {
    block_update(registry, rules, packet, BLOCK_POSITION1_14);
}

pub(crate) fn register_block_update_1_8(registry: &mut Registry, rules: Rules, packet: PacketType) {
    block_update(registry, rules, packet, BLOCK_POSITION1_8);
}

fn block_update(registry: &mut Registry, rules: Rules, packet: PacketType, position: &'static Named<impl Position>) {
    if !changes_ids(&rules.data().block_states) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(position)?;
        let state = wrapper.passthrough(VAR_INT)?;
        *state = rules.new_block_state(*state);
        Ok(())
    });
}

pub(crate) fn register_section_blocks_update_1_20(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().block_states) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(LONG)?; // Position of the section
        for change in wrapper.passthrough(VAR_LONG_BLOCK_CHANGE_ARRAY)? {
            change.block = rules.new_block_state(change.block);
        }
        Ok(())
    });
}

/// `registerLevelEvent1_21`
pub(crate) fn register_level_event_1_13(registry: &mut Registry, rules: Rules, packet: PacketType) {
    level_event(registry, rules, packet, true);
}

pub(crate) fn register_level_event_1_21(registry: &mut Registry, rules: Rules, packet: PacketType) {
    level_event(registry, rules, packet, false);
}

fn level_event(registry: &mut Registry, rules: Rules, packet: PacketType, has_records: bool) {
    let data = rules.data();
    if !changes_ids(&data.items) && !changes_ids(&data.block_states) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        let id = *wrapper.passthrough(INT)?;
        wrapper.passthrough(BLOCK_POSITION1_14)?;
        let of = wrapper.passthrough(INT)?;
        if has_records && id == RECORD_PLAYS && data.items.is_some() {
            *of = rules.new_item(*of).unwrap_or(-1);
        } else if id == BLOCK_BREAKS && data.block_states.is_some() {
            *of = rules.new_block_state(*of);
        }
        Ok(())
    });
}

pub(crate) fn register_block_entity_data_1_18(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(BLOCK_POSITION1_14)?;
        let of_type = wrapper.read(VAR_INT)?;
        let new = rules.data().block_entities.as_ref().map_or(Some(of_type), |it| it.ids.get(of_type));
        let Some(new) = new else {
            wrapper.cancel();
            return Ok(());
        };
        wrapper.write(VAR_INT, new);
        let has_name = rules.version_types().is_some_and(|(before, _)| before.chunk.has_names);
        let tag_type = if has_name { NAMED_COMPOUND_TAG } else { TRUSTED_COMPOUND_TAG };
        // Its place is only known in a chunk
        let mut entity = BlockEntity { xz: 0, y: 0, of_type: new, tag: wrapper.read(tag_type)? };
        if entity.tag.is_some() {
            rules.handle_block_entity(context, &mut entity)?;
        }
        wrapper.write(tag_type, entity.tag);
        Ok(())
    });
}

pub(crate) fn register_level_chunk_1_18(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let chunk = handle_chunk_1_18(rules, wrapper, context)?;
        rules.handle_chunk(context, chunk)?;
        handle_block_entities(rules, context, chunk)
    });
}

pub(crate) type ChangeOldChunk = fn(&mut Context<'_>, &mut OldChunk) -> Result<(), Error>;

/// Until 1.16.4. The change comes after the ids are new.
pub(crate) fn register_level_chunk(
    registry: &mut Registry,
    rules: Rules,
    packet: PacketType,
    [before, after]: [&'static Named<OldChunkType>; 2],
    change: Option<ChangeOldChunk>,
) {
    registry.register(packet, move |wrapper, context| {
        let mut chunk = wrapper.read(before)?;
        handle_old_chunk(rules, &mut chunk)?;
        change.map_or(Ok(()), |it| it(context, &mut chunk))?;
        wrapper.write(after, chunk);
        Ok(())
    });
}

/// `handleChunk`
pub(crate) fn handle_old_chunk(rules: Rules, chunk: &mut OldChunk) -> Result<(), Error> {
    let mut sections = chunk.sections.iter_mut().flatten();
    sections.try_for_each(|it| it.blocks.replace_ids(BLOCKS_PER_SECTION, |it| rules.new_block_state(it)))
}

/// Reads and writes a chunk with new ids for its blocks
pub(crate) fn handle_chunk_1_18<'a>(rules: Rules, wrapper: &'a mut Wrapper<'_>, context: &mut Context<'_>) -> Result<&'a mut Chunk, Error> {
    let world = context.world();
    let sections = usize::try_from(world.sections).ok().filter(|it| *it > 0).ok_or(ErrorKind::Malformed("a chunk without a world"))?;
    if world.biomes == -1 {
        return Err(ErrorKind::Malformed("a chunk without the names of biomes").into());
    }
    let (Some(states), Some((before, after))) = (&rules.data().block_states, rules.version_types()) else {
        return Err(ErrorKind::Malformed("a chunk without blocks").into());
    };
    let biome_bits = ceil_log2(world.biomes);
    let chunk_type = |format: ChunkFormat, states: u32| {
        let block_bits = ceil_log2(i32::try_from(states).unwrap_or(i32::MAX));
        Arc::new(Named::new("chunk", ChunkType { format, sections, block_bits, biome_bits }))
    };
    let (before, after) = (chunk_type(before.chunk, states.ids.size), chunk_type(after.chunk, states.ids.mapped_size));
    let chunk = wrapper.passthrough_and_map(&before, &after)?;
    if !states.ids.is_identity() {
        for section in &mut chunk.sections {
            section.blocks.replace_ids(BLOCKS_PER_SECTION, |it| rules.new_block_state(it))?;
        }
    }
    Ok(chunk)
}

/// Gives block entities their new types, and leaves out those that the client doesn't know
pub(crate) fn handle_block_entities(rules: Rules, context: &mut Context<'_>, chunk: &mut Chunk) -> Result<(), Error> {
    if let Some(mappings) = &rules.data().block_entities {
        chunk.block_entities.retain_mut(|entity| match mappings.ids.get(entity.of_type) {
            Some(new) => {
                entity.of_type = new;
                true
            }
            None => false,
        });
    }
    for entity in &mut chunk.block_entities {
        if entity.tag.is_some() {
            rules.handle_block_entity(context, entity)?;
        }
    }
    Ok(())
}

/// The texts on signs, and the items that somebody can see in a block
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/block/BlockRewriter1_21_5.java
pub(crate) fn handle_block_entity_1_21_5(rules: Rules, context: &mut Context<'_>, of_type: i32, tag: &mut Compound) -> Result<(), Error> {
    if !rules.has_texts() {
        return Ok(());
    }
    match rules.data().block_entities.as_ref().and_then(|it| it.mapped_name(of_type)) {
        Some("sign" | "hanging_sign") => {
            for side in ["front_text", "back_text"] {
                let Some(side) = nbt::compound(tag, side) else { continue };
                for messages in ["messages", "filtered_messages"] {
                    text::process(rules, context, side.get_mut(messages).filter(|it| it.as_list().is_some()))?;
                }
            }
            Ok(())
        }
        Some("shelf" | "campfire") => nbt::compounds(tag, "Items").into_iter().flatten().try_for_each(|it| show_item(rules, context, it)),
        Some("vault") => {
            let item = nbt::compound(tag, "shared_data").and_then(|it| nbt::compound(it, "display_item"));
            item.map_or(Ok(()), |it| show_item(rules, context, it))
        }
        _ => Ok(()),
    }
}

fn show_item(rules: Rules, context: &mut Context<'_>, item: &mut Compound) -> Result<(), Error> {
    if item.get("id").is_some_and(|it| it.as_text().is_some()) { text::handle_show_item(rules, context, item) } else { Ok(()) }
}
