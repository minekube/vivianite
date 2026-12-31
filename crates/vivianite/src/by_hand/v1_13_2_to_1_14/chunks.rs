//! Light gets a packet of its own, and a chunk says how high its columns are

use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::{CHUNK_1_14, COLUMNS, OldChunk, SectionLight, chunk_1_13, height_map, light_at, set_light};
use crate::data::tables::{MOTION_BLOCKING_1_14, NON_FULL_BLOCKS_1_14};
use crate::generated::v1_13_2_to_1_14::RULES;
use crate::java::NULL;
use crate::nbt::{Compound, Tag};
use crate::packets::clientbound_play_1_14::{LIGHT_UPDATE, SET_CHUNK_CACHE_CENTER};
use crate::types::{BYTE_ARRAY_PRIMITIVE, VAR_INT};
use crate::{Context, Error, Wrapper};

const EDGE: usize = 16;
const FULL: &[u8] = &[0xFF; BLOCKS_PER_SECTION / 2];
const MAX_LIGHT: u8 = 15;
/// Air, air in the void and in caves before 1.14
const AIR: [i32; 3] = [0, 8591, 8592];
/// All sections, with the one below and the one above the world
const EVERYWHERE: i32 = 0x3FFFF;

/// Where the block next to it is on an axis with the places `at`, if it is in the same section
fn beside(place: usize, at: usize, is_after: bool) -> Option<usize> {
    let is_inside = if is_after { place / at % EDGE + 1 < EDGE } else { !(place / at).is_multiple_of(EDGE) };
    is_inside.then(|| if is_after { place + at } else { place.wrapping_sub(at) })
}

/// The light at a block that it lets through, from what is next to it. A light goes down by one with each block, but not from the sky above.
struct Beside {
    block: u8,
    sky: u8,
}

impl Beside {
    fn look(&mut self, light: &SectionLight, place: usize, is_above: bool) {
        if self.block != MAX_LIGHT {
            match light_at(&light.block, place) {
                MAX_LIGHT => self.block = MAX_LIGHT - 1,
                next if next > self.block => self.block = next - 1,
                _ => {}
            }
        }
        if let Some(sky) = light.sky.as_ref().filter(|_| self.sky != MAX_LIGHT) {
            match light_at(sky, place) {
                MAX_LIGHT => self.sky = if is_above { MAX_LIGHT } else { MAX_LIGHT - 1 },
                next if next > self.sky => self.sky = next - 1,
                _ => {}
            }
        }
    }
}

/// `setNonFullLight`: the block has none itself before 1.14
fn light_block(all: &mut [Option<SectionLight>], section: usize, place: usize) {
    let mut beside_it = Beside { block: 0, sky: 0 };
    let light = |section: usize| all.get(section).and_then(Option::as_ref);
    const TOP: usize = COLUMNS * (EDGE - 1);
    // North, south, east, west, above and below, where above counts otherwise. Nobody knows the chunks next to this one.
    let inside = [(EDGE, false), (EDGE, true), (1, true), (1, false), (COLUMNS, true), (COLUMNS, false)];
    for (at, is_after) in inside {
        let is_above = at == COLUMNS && is_after;
        let (section, place) = match beside(place, at, is_after) {
            Some(place) => (Some(section), place),
            None if at != COLUMNS => continue,
            None if is_after => (section.checked_add(1), place % COLUMNS),
            None => (section.checked_sub(1), place % COLUMNS + TOP),
        };
        if let Some(light) = section.and_then(light) {
            beside_it.look(light, place, is_above);
        }
    }
    let Some(light) = all.get_mut(section).and_then(Option::as_mut) else { return };
    if beside_it.sky != 0 {
        set_light(light.sky.get_or_insert_with(|| Box::new([0; BLOCKS_PER_SECTION / 2])), place, beside_it.sky);
    }
    if beside_it.block != 0 {
        set_light(&mut light.block, place, beside_it.block);
    }
}

/// Gives the blocks their new ids and light, and returns the height maps
fn change(chunk: &mut OldChunk) -> Result<Compound, Error> {
    let air = AIR.map(|it| RULES.new_block_state(it));
    let mut blocking = [0_u16; COLUMNS];
    let mut surface = [0_u16; COLUMNS];
    for (index, section) in chunk.sections.iter_mut().enumerate() {
        let Some(section) = section else { continue };
        section.blocks.set_ids(|id| RULES.new_block_state(id));
        section.filled = 0;
        if section.blocks.ids().iter().all(|it| air.contains(it)) {
            continue;
        }
        // Whether a block is air, stops who walks and is smaller than a whole one
        let ids = section.blocks.ids().iter();
        let kinds: Vec<_> =
            ids.map(|it| (air.contains(it), MOTION_BLOCKING_1_14.contains(*it), NON_FULL_BLOCKS_1_14.contains(*it))).collect();
        for place in 0..BLOCKS_PER_SECTION {
            let (is_air, is_blocking, is_smaller) = *kinds.get(section.blocks.index(place)).ok_or(NULL)?;
            if is_air {
                continue;
            }
            section.filled += 1;
            let height = (index * EDGE + place / COLUMNS + 1) as u16;
            if let Some(it) = surface.get_mut(place % COLUMNS) {
                *it = height;
            }
            if let Some(it) = blocking.get_mut(place % COLUMNS).filter(|_| is_blocking) {
                *it = height;
            }
            if is_smaller {
                light_block(&mut chunk.light, index, place);
            }
        }
    }
    let mut heights = Compound::new();
    heights.put("MOTION_BLOCKING", Tag::LongArray(height_map(&blocking)));
    heights.put("WORLD_SURFACE", Tag::LongArray(height_map(&surface)));
    Ok(heights)
}

/// The packet with the light of a chunk
fn light_of(chunk: &OldChunk) -> Wrapper<'static> {
    let is_whole = chunk.biomes.is_some();
    let mut sky_mask = if is_whole { EVERYWHERE } else { 0 };
    let mut block_mask = 0;
    let all = || (0..chunk.sections.len()).map(|it| chunk.light.get(it).and_then(Option::as_ref));
    for (place, light) in all().enumerate() {
        let Some(light) = light else { continue };
        if light.sky.is_some() {
            sky_mask |= 2 << place;
        }
        block_mask |= 2 << place;
    }
    let mut packet = Wrapper::new(LIGHT_UPDATE);
    for number in [chunk.x, chunk.z, sky_mask, block_mask, 0, 0] {
        packet.write(VAR_INT, number);
    }
    // Java says that a client without the light of the sky becomes slow
    if is_whole {
        packet.write(BYTE_ARRAY_PRIMITIVE, FULL.to_vec());
    }
    for light in all() {
        match light.and_then(|it| it.sky.as_ref()) {
            Some(sky) => packet.write(BYTE_ARRAY_PRIMITIVE, sky.to_vec()),
            None if is_whole => packet.write(BYTE_ARRAY_PRIMITIVE, FULL.to_vec()),
            None => {}
        }
    }
    if is_whole {
        packet.write(BYTE_ARRAY_PRIMITIVE, FULL.to_vec());
    }
    for light in all().flatten() {
        packet.write(BYTE_ARRAY_PRIMITIVE, light.block.to_vec());
    }
    packet
}

// Instead of: WorldPacketRewriter1_14.register/1 LEVEL_CHUNK #9ac627dd
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut chunk = wrapper.read(chunk_1_13(context.world().environment))?;
    chunk.height_tag = Some(change(&mut chunk)?);
    let light = light_of(&chunk);
    chunk.light = Vec::new();
    // The client forgets chunks that are too far away from where it thinks the player is. Java wants to say it only when they are, but its
    // `isForceSendCenterChunk` is never set back to `false`, so it says it for each chunk.
    let mut center = Wrapper::new(SET_CHUNK_CACHE_CENTER);
    center.write(VAR_INT, chunk.x);
    center.write(VAR_INT, chunk.z);
    context.send(center)?;
    context.send(light)?;
    wrapper.write(CHUNK_1_14, chunk);
    Ok(())
}
