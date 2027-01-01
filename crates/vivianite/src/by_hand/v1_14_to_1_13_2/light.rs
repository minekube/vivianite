//! Light has a packet of its own since 1.14, which comes before the chunk. Before that it was in the chunk.

use std::collections::BTreeMap;

use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::{CHUNK_1_14, LightOfBlocks, SECTIONS, SectionLight, chunk_1_13, set_light};
use crate::data::tables::NON_FULL_BLOCKS_1_14;
use crate::generated::v1_14_to_1_13_2::RULES;
use crate::generated::v1_14_to_1_13_2::protocol_storables1_14::ProtocolStorables1_14;
use crate::squeezed::Squeezed;
use crate::state::Environment;
use crate::types::{BYTE_ARRAY_PRIMITIVE, VAR_INT};
use crate::{Context, Error, ErrorKind, Input, Wrapper};

const HALF: usize = BLOCKS_PER_SECTION / 2;
const FULL: LightOfBlocks = [0xFF; HALF];
const WRONG_LENGTH: ErrorKind = ErrorKind::Malformed("the light of a section");

/// How the light of a section is kept. Most of them have the same everywhere, and those need two bytes.
const MISSING: u8 = 0;
const UNIFORM: u8 = 1;
const VARIED: u8 = 2;
/// Of another length, which is an error once a chunk needs it
const WRONG: u8 = 3;

/// The light of each chunk of a world, first that of the sky for each section and then that of blocks
// Instead of: ChunkLightStorage #8fe4f913
#[derive(Debug, Clone, Default)]
pub(crate) struct ChunkLightStorage {
    chunks: BTreeMap<(i32, i32), Squeezed>,
    bytes: usize,
}

/// `getChunkSectionIndex` has so many bits for each of them
fn key(x: i32, z: i32) -> (i32, i32) {
    (x & 0x3FF_FFFF, z & 0x3FF_FFFF)
}

impl ChunkLightStorage {
    const MAX_CHUNKS: usize = 65536;
    const MAX_BYTES: usize = 128 << 20;

    fn store(&mut self, x: i32, z: i32, light: &[u8]) -> Result<(), Error> {
        if self.chunks.len() >= Self::MAX_CHUNKS && !self.chunks.contains_key(&key(x, z)) {
            return Err(ErrorKind::Limit("chunks").into());
        }
        let light = Squeezed::new(light);
        let added = light.len();
        let old = self.chunks.insert(key(x, z), light).map_or(0, |it| it.len());
        self.bytes = (self.bytes + added).saturating_sub(old);
        if self.bytes > Self::MAX_BYTES { Err(ErrorKind::Limit("the light of chunks").into()) } else { Ok(()) }
    }

    fn forget(&mut self, x: i32, z: i32) {
        self.bytes = self.bytes.saturating_sub(self.chunks.remove(&key(x, z)).map_or(0, |it| it.len()));
    }
}

fn storage<'a>(context: &'a mut Context<'_>) -> Result<&'a mut ChunkLightStorage, Error> {
    Ok(&mut context.storage::<ProtocolStorables1_14>()?.chunk_light_storage)
}

// Instead of: ChunkLightStorage.clear/0 #15abddda
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    *storage(context)? = ChunkLightStorage::default();
    Ok(())
}

// Instead of: ChunkLightStorage.unloadChunk/2 #485dbf39
pub(crate) fn unload(context: &mut Context<'_>, x: i32, z: i32) -> Result<(), Error> {
    storage(context)?.forget(x, z);
    Ok(())
}

// Instead of: Protocol1_14To1_13_2.registerPackets/0 LIGHT_UPDATE #3fdf82ce
pub(crate) fn update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (x, z) = (wrapper.read(VAR_INT)?, wrapper.read(VAR_INT)?);
    let masks = [wrapper.read(VAR_INT)?, wrapper.read(VAR_INT)?];
    let empty = [wrapper.read(VAR_INT)?, wrapper.read(VAR_INT)?];
    let mut light = Vec::new();
    for (mask, empty) in masks.into_iter().zip(empty) {
        // There is also some for the sections below and above the world
        for place in 0..SECTIONS + 2 {
            let is_inside = (1..=SECTIONS).contains(&place);
            if mask >> place & 1 != 0 {
                let part = wrapper.read(BYTE_ARRAY_PRIMITIVE)?;
                match part.first() {
                    _ if !is_inside => {}
                    Some(first) if part.len() == HALF && part.iter().all(|it| it == first) => light.extend([UNIFORM, *first]),
                    Some(_) if part.len() == HALF => {
                        light.push(VARIED);
                        light.extend_from_slice(&part);
                    }
                    _ => light.push(WRONG),
                }
            } else if is_inside && empty >> place & 1 != 0 {
                light.extend([UNIFORM, 0]);
            } else if is_inside {
                light.push(MISSING);
            }
        }
    }
    storage(context)?.store(x, z, &light)?;
    wrapper.cancel();
    Ok(())
}

fn take(input: &mut Input<'_>) -> Result<Option<Result<LightOfBlocks, Error>>, Error> {
    Ok(match input.u8()? {
        UNIFORM => Some(Ok([input.u8()?; HALF])),
        VARIED => Some(Ok(input.array()?)),
        WRONG => Some(Err(WRONG_LENGTH.into())),
        _ => None,
    })
}

// Instead of: BlockItemPacketRewriter1_14.registerPackets/0 LEVEL_CHUNK #0a51e4d7
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let mut chunk = wrapper.read(CHUNK_1_14)?;
    let mut known = Vec::new();
    if let Some(all) = storage(context)?.chunks.get(&key(chunk.x, chunk.z)) {
        let all = all.bytes()?;
        let input = &mut Input::new(&all, 0);
        for _ in 0..SECTIONS * 2 {
            known.push(take(input)?);
        }
    }
    let mut known = known.into_iter();
    let sky: Vec<_> = known.by_ref().take(SECTIONS).collect();
    let mut parts = sky.into_iter().chain(std::iter::repeat_with(|| None)).zip(known.chain(std::iter::repeat_with(|| None)));
    for section in &mut chunk.sections {
        let (sky, block) = parts.next().unwrap_or_default();
        let Some(section) = section else {
            chunk.light.push(None);
            continue;
        };
        let mut block = Box::new(block.unwrap_or(Ok(FULL))?);
        let sky = if environment == Environment::Normal { Some(Box::new(sky.unwrap_or(Ok(FULL))?)) } else { None };
        // The client would light these blocks itself, `fix-non-full-blocklight`
        if section.filled != 0 {
            for place in section.blocks.places_of(BLOCKS_PER_SECTION, |id| NON_FULL_BLOCKS_1_14.contains(id)) {
                set_light(&mut block, place, 0);
            }
        }
        chunk.light.push(Some(SectionLight { block, sky }));
        section.blocks.set_ids(|id| RULES.new_block_state(id));
    }
    wrapper.write(chunk_1_13(environment), chunk);
    Ok(())
}
