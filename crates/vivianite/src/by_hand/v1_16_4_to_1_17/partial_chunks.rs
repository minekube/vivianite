//! What the client has of chunks that came in parts, as since 1.17 there are only whole ones
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_16_4to1_17/storage/PartialChunkStorage.java

use crate::chunk::old::SECTIONS;
use crate::chunk::{BLOCKS_PER_SECTION, Section};
use crate::generated::v1_16_4_to_1_17::RULES;
use crate::generated::v1_16_4_to_1_17::protocol_storables1_17::ProtocolStorables1_17;
use crate::types::{BLOCK_POSITION1_14, BlockChange, INT, LONG, VAR_INT, VAR_LONG_BLOCK_CHANGE_ARRAY};
use crate::{Context, Error, Wrapper};

/// Every chunk has up to 16 sections with 8 KiB each, so a player has 4 MiB at most
const MAX_CHUNKS: usize = 32;

type States = Box<[u16]>;

#[derive(Debug, Clone)]
struct PartialChunk {
    place: (i32, i32),
    sections: [Option<States>; SECTIONS],
}

/// Block states of sections that were sent, so that later parts only need to send what changed
// Instead of: PartialChunkStorage #d29fd1f6
#[derive(Debug, Clone, Default)]
pub(crate) struct PartialChunkStorage {
    /// The one that was used last is at the end
    chunks: Vec<PartialChunk>,
}

impl PartialChunkStorage {
    fn find(&mut self, x: i32, z: i32) -> Option<&mut PartialChunk> {
        let place = self.chunks.iter().position(|it| it.place == (x, z))?;
        self.chunks.get_mut(place..)?.rotate_left(1);
        self.chunks.last_mut()
    }

    // Instead of: PartialChunkStorage.sections/3 #3f3a6a56
    pub(crate) fn sections(&mut self, x: i32, z: i32) -> Option<&mut [Option<States>; SECTIONS]> {
        if self.find(x, z).is_none() {
            if self.chunks.len() >= MAX_CHUNKS {
                self.chunks.remove(0);
            }
            self.chunks.push(PartialChunk { place: (x, z), sections: Default::default() });
        }
        self.chunks.last_mut().map(|it| &mut it.sections)
    }

    // Instead of: PartialChunkStorage.section/3 #2746656a
    pub(crate) fn section(&mut self, x: i32, y: i32, z: i32) -> Option<&mut States> {
        self.find(x, z)?.sections.get_mut(usize::try_from(y).ok()?)?.as_mut()
    }
}

fn chunks<'a>(context: &'a mut Context<'_>) -> Result<&'a mut PartialChunkStorage, Error> {
    Ok(&mut context.storage::<ProtocolStorables1_17>()?.partial_chunks)
}

// Instead of: PartialChunkStorage.isEmpty/0 #be76275a
pub(crate) fn is_empty(context: &mut Context<'_>) -> Result<bool, Error> {
    Ok(chunks(context)?.chunks.is_empty())
}

// Instead of: PartialChunkStorage.setBlock/4 #4fff3952
pub(crate) fn set_block(context: &mut Context<'_>, x: i32, y: i32, z: i32, block: i32) -> Result<(), Error> {
    if let Some(states) = chunks(context)?.section(x >> 4, y >> 4, z >> 4) {
        put(states, (x & 15, y & 15, z & 15), block);
    }
    Ok(())
}

fn put(states: &mut States, (x, y, z): (i32, i32, i32), block: i32) {
    if let Some(state) = usize::try_from(y << 8 | z << 4 | x).ok().and_then(|it| states.get_mut(it)) {
        *state = block as u16;
    }
}

// Instead of: PartialChunkStorage.removeChunk/2 #72f14320
pub(crate) fn remove(context: &mut Context<'_>, x: i32, z: i32) -> Result<(), Error> {
    chunks(context)?.chunks.retain(|it| it.place != (x, z));
    Ok(())
}

// Instead of: WorldPacketRewriter1_17.register/1 FORGET_LEVEL_CHUNK #8ff34ac3
pub(crate) fn forget_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (x, z) = (*wrapper.passthrough(INT)?, *wrapper.passthrough(INT)?);
    remove(context, x, z)
}

// Instead of: PartialChunkStorage.clear/0 #837d17ed
// Instead of: WorldPacketRewriter1_17.register/1 LOGIN #e11bbe06
// Instead of: WorldPacketRewriter1_17.register/1 RESPAWN #e11bbe06
pub(crate) fn clear(_: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    chunks(context)?.chunks = Vec::new();
    Ok(())
}

// Instead of: WorldPacketRewriter1_17.register/1 BLOCK_UPDATE #ac0673a0
// Instead of: WorldPacketRewriter1_17.register/1 BLOCK_BREAK_ACK #ac0673a0
pub(crate) fn block_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.get(BLOCK_POSITION1_14, 0)?;
    let block = *wrapper.get(VAR_INT, 0)?;
    set_block(context, position.x, position.y, position.z, block)
}

// Instead of: WorldPacketRewriter1_17.register/1 SECTION_BLOCKS_UPDATE #304e4a8c
pub(crate) fn blocks_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let place = *wrapper.get(LONG, 0)?;
    let (x, y, z) = ((place >> 42) as i32, (place << 44 >> 44) as i32, (place << 22 >> 42) as i32);
    let Some(states) = chunks(context)?.section(x, y, z) else { return Ok(()) };
    for it in wrapper.get(VAR_LONG_BLOCK_CHANGE_ARRAY, 0)? {
        put(states, (it.x.into(), i32::from(it.y) & 15, it.z.into()), it.block);
    }
    Ok(())
}

/// What changed in a section, which is all of it if the client has nothing of it from us
pub(super) fn changes(section: &Section, sent: &mut Option<States>) -> Result<Vec<BlockChange>, Error> {
    let sends_all = sent.is_none();
    let sent = sent.get_or_insert_with(|| vec![0; BLOCKS_PER_SECTION].into());
    let mut changes = Vec::new();
    for (index, sent) in sent.iter_mut().enumerate() {
        let block = RULES.new_block_state(section.blocks.id(index)?);
        if sends_all || *sent != block as u16 {
            *sent = block as u16;
            changes.push(BlockChange { x: (index & 15) as u8, y: (index >> 8) as i16, z: (index >> 4 & 15) as u8, block });
        }
    }
    Ok(changes)
}
