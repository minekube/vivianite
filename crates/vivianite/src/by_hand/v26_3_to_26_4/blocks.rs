//! Biomes for clients that have one for each block, where older versions have one for four blocks in each direction
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/BlockPacketRewriter26_4.java

use crate::chunk::{BLOCKS_PER_SECTION, Chunk, ChunkBiomesType, Palette, ceil_log2};
use crate::generated::v26_3_to_26_4::protocol_storables26_4::ProtocolStorables26_4;
use crate::types::{CHUNK_POSITION, Named, VAR_INT};
use crate::version_types::{TYPES_26_3, TYPES_26_4};
use crate::{Context, Error, ErrorKind, ProtocolVersion, Wrapper};
use std::sync::Arc;

// Instead of: BlockPacketRewriter26_4.registerChunksBiomes/1 packetType #970fc561
pub(crate) fn handle_chunks_biomes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (sections, bits) = (context.world().sections, ceil_log2(context.world().biomes));
    let before = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_26_3.chunk, sections, bits)));
    let after = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_26_4.chunk, sections, bits)));
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        let position = *wrapper.passthrough(CHUNK_POSITION)?;
        let biomes = wrapper.passthrough_and_map(&before, &after)?;
        *biomes = upgrade(context, &biomes.iter().collect::<Vec<_>>(), position.x(), position.z())?;
    }
    Ok(())
}

// Instead of: BlockPacketRewriter26_4.handleChunk1_18/1 #14c0451f
pub(crate) fn handle_chunk(context: &mut Context<'_>, chunk: &mut Chunk) -> Result<(), Error> {
    let biomes = upgrade(context, &chunk.sections.iter().map(|it| &it.biomes).collect::<Vec<_>>(), chunk.x, chunk.z)?;
    chunk.sections.iter_mut().zip(biomes).for_each(|(section, biomes)| section.biomes = biomes);
    Ok(())
}

fn upgrade(context: &mut Context<'_>, biomes: &[&Palette], x: i32, z: i32) -> Result<Vec<Palette>, Error> {
    if context.route().server() < ProtocolVersion::V1_15 {
        return repeat_columns(biomes);
    }
    if !context.route().settings().emulate_26_3_biome_zoom {
        return biomes.iter().map(|it| expand(it)).collect();
    }
    let min_section = context.world().min_y >> 4;
    let seed = context.storage::<ProtocolStorables26_4>()?.biome_zoom_seed;
    zoom(biomes, [x, z].map(|it| it.wrapping_mul(4)), min_section, seed)
}

/// The place of the quart in which a block is
const fn quart_of(block: usize) -> usize {
    block >> 10 << 4 | (block >> 6 & 3) << 2 | block >> 2 & 3
}

/// `expandBiomes`: 16 times as much is sent, unless there is only one biome
fn expand(quarts: &Palette) -> Result<Palette, Error> {
    match quarts.ids() {
        [] => Ok(Palette::empty()),
        [id] => Ok(Palette::single(*id)),
        ids => Palette::packed(ids.to_vec(), (0..BLOCKS_PER_SECTION).map(|it| quarts.index(quart_of(it)) as u8)),
    }
}

/// `expandBiomes1_15`: until 1.14.4 there is one biome for each column. The step to 1.15 leaves them as they are, 64 in each section.
fn repeat_columns(sections: &[&Palette]) -> Result<Vec<Palette>, Error> {
    const NO_SECTION: ErrorKind = ErrorKind::Malformed("a chunk without sections");
    let of_column = |it: usize| sections.get(it >> 6).ok_or(NO_SECTION)?.id(it & 63);
    let columns = (0..256).map(of_column).collect::<Result<Vec<_>, Error>>()?;
    let layer = Palette::of(columns.into_iter());
    let section = match layer.ids() {
        [id] => Palette::single(*id),
        ids => Palette::packed(ids.to_vec(), (0..BLOCKS_PER_SECTION).map(|it| layer.index(it & 0xFF) as u8))?,
    };
    Ok(vec![section; sections.len()])
}

/// How many corners of quarts there are in each direction around a section
const CORNERS: usize = 6;
/// Up to four blocks from a corner, which way each axis is shifted
type Offsets = [[f64; 3]; CORNERS * CORNERS * CORNERS];

/// `zoomBiomes`: the borders that a client of 26.3 would have made from the seed. What is in the next chunks is not known here, so
/// the edge of the chunk goes on there.
fn zoom(quarts: &[&Palette], [min_x, min_z]: [i32; 2], min_section: i32, seed: i64) -> Result<Vec<Palette>, Error> {
    let max_y = (quarts.len() * 4).saturating_sub(1);
    let mut offsets: Offsets = [[0.0; 3]; _];
    let mut zoomed = Vec::with_capacity(quarts.len());
    for section in 0..quarts.len() {
        // One layer of quarts below the section and one above belong to it
        let mut ids = Vec::new();
        let mut window = [0; CORNERS * 16];
        for (place, index) in window.iter_mut().enumerate() {
            let y = (section * 4 + (place >> 4)).saturating_sub(1).min(max_y);
            let palette = quarts.get(y >> 2).ok_or(ErrorKind::Malformed("a section"))?;
            let id = match palette.ids() {
                [id] => *id,
                _ => palette.id((y & 3) << 4 | place & 15)?,
            };
            *index = ids.iter().position(|it| *it == id).unwrap_or_else(|| {
                ids.push(id);
                ids.len() - 1
            }) as u8;
        }
        zoomed.push(if let [id] = ids.as_slice() {
            Palette::single(*id)
        } else {
            make_offsets(&mut offsets, seed, [min_x, min_section.wrapping_add(section as i32).wrapping_mul(4), min_z]);
            let blocks = (0..BLOCKS_PER_SECTION).map(|it| zoom_block(it, &window, &offsets));
            Palette::packed(ids, blocks)?
        });
    }
    Ok(zoomed)
}

/// The biome of the nearest of the eight corners around a block
fn zoom_block(block: usize, window: &[u8; CORNERS * 16], offsets: &Offsets) -> u8 {
    // Blocks are shifted by half a quart. Corners are counted from the one before the section.
    let [x, y, z] = [block & 15, block >> 8, block >> 4 & 15].map(|it| it + 2);
    let mut nearest = (f64::INFINITY, 0);
    for corner in 0..8 {
        let shift = [corner >> 2 & 1, corner >> 1 & 1, corner & 1];
        let [corner_x, corner_y, corner_z] = [x / 4 + shift[0], y / 4 + shift[1], z / 4 + shift[2]];
        let offset = offsets.get((corner_y * CORNERS + corner_z) * CORNERS + corner_x).copied().unwrap_or_default();
        let square = |block: usize, axis: usize| {
            let distance =
                (block & 3) as f64 * 0.25 - shift.get(axis).copied().unwrap_or(0) as f64 + offset.get(axis).copied().unwrap_or(0.0);
            distance * distance
        };
        // The order of the sum decides about the last bits
        let distance = square(z, 2) + square(y, 1) + square(x, 0);
        if nearest.0 > distance {
            let inside = |corner: usize| corner.clamp(1, 4) - 1;
            nearest = (distance, window.get(corner_y << 4 | inside(corner_z) << 2 | inside(corner_x)).copied().unwrap_or(0));
        }
    }
    nearest.1
}

/// `computeFiddles`
fn make_offsets(offsets: &mut Offsets, seed: i64, min: [i32; 3]) {
    // At the end of all numbers Java makes none of them, and those of the section before stay
    let range = |min: i32| {
        let (first, end) = (min.wrapping_sub(1), min.wrapping_add(5));
        first..end
    };
    let mut places = offsets.iter_mut();
    for y in range(min[1]) {
        for z in range(min[2]) {
            for x in range(min[0]) {
                let mut random = [x, y, z, x, y, z].into_iter().fold(seed, |random, it| next_random(random, it.into()));
                let Some(offset) = places.next() else { return };
                for axis in offset {
                    *axis = (((random >> 24) & 1023) as f64 / 1024.0 - 0.5) * 0.9;
                    random = next_random(random, seed);
                }
            }
        }
    }
}

fn next_random(random: i64, increment: i64) -> i64 {
    let factor = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    random.wrapping_mul(factor).wrapping_add(increment)
}
