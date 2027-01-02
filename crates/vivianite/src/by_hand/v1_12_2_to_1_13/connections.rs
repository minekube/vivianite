//! Fences, doors, chests and others look different next to some blocks. Until 1.12.2 a client finds that out itself, since 1.13 the server says it.

mod handlers;
mod storage;

pub use storage::BlockConnectionStorage;
pub(super) use storage::place_of;

use crate::chunk::old::OldChunk;
use crate::chunk::{BLOCKS_PER_SECTION, Palette};
use crate::data::connections::Block;
use crate::data::tables::CONNECTIONS_1_13 as BLOCKS;
use crate::types::{BlockChange, BlockFace, BlockPosition};
use crate::{Error, ProtocolVersion};

/// In the order of Java
const FACES: [BlockFace; 6] = [BlockFace::NORTH, BlockFace::SOUTH, BlockFace::EAST, BlockFace::WEST, BlockFace::TOP, BlockFace::BOTTOM];

/// `ConnectionData.connects`, the same as `getConnectionHandler(state) != null`
pub fn connects(state: i32) -> bool {
    BLOCKS.block(state).is_some_and(Block::has_handler)
}

/// `ConnectionData.isWelcome`: whether others look for it
pub fn is_welcome(state: i32) -> bool {
    BLOCKS.block(state).is_some_and(Block::is_welcome)
}

/// A CHUNK_BLOCKS_UPDATE for a chunk next to a new one
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeighbourUpdate {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub records: Vec<BlockChange>,
}

/// What a block sees around it: a chunk that isn't stored yet, and for the rest what is
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/providers/UserBlockData.java
pub(super) struct Around<'a> {
    storage: &'a mut BlockConnectionStorage,
    chunk: Option<&'a OldChunk>,
}

impl Around<'_> {
    /// The blocks of the chunk where a place is, unless it has none there, and which of them it is
    fn in_chunk(&self, position: BlockPosition) -> Option<(&Palette, usize)> {
        let chunk = self.chunk.filter(|it| (it.x, it.z) == (position.x >> 4, position.z >> 4))?;
        let section = usize::try_from(position.y >> 4).ok().and_then(|it| chunk.sections.get(it)?.as_ref())?;
        Some((&section.blocks, place_of(position)))
    }

    fn get(&mut self, position: BlockPosition) -> i32 {
        let Some((blocks, place)) = self.in_chunk(position) else { return self.storage.get(position) };
        blocks.id(place).unwrap_or_else(|_| {
            self.storage.has_read_nothing = true;
            0
        })
    }
}

fn blocks_of(chunk: &mut OldChunk, section: usize) -> Option<&mut Palette> {
    chunk.sections.get_mut(section)?.as_mut().map(|it| &mut it.blocks)
}

/// All of these take the version of the server, as blocks connect to others in 1.8 and until 1.11.2
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/ConnectionData.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/providers/BlockConnectionProvider.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/providers/PacketBlockConnectionProvider.java
impl BlockConnectionStorage {
    /// `ConnectionData.connect`: the state that a block has between those that are around it
    pub fn connect(&mut self, server: ProtocolVersion, position: BlockPosition, state: i32) -> i32 {
        Around { storage: self, chunk: None }.connect(server, position, state)
    }

    /// `ConnectionData.update`: a BLOCK_UPDATE for each of these has to follow, in this order
    pub fn update(&mut self, server: ProtocolVersion, position: BlockPosition) -> Result<[Option<(BlockPosition, i32)>; 6], Error> {
        // Then the client has the same blocks as we do
        let is_in_sync = !self.recently_modified(position);
        let mut updates = [None; 6];
        for (face, update) in FACES.into_iter().zip(&mut updates) {
            let position = position.relative(face);
            let state = self.get(position);
            if !connects(state) {
                continue;
            }
            let new = self.connect(server, position, state);
            if new == state && is_in_sync {
                continue;
            }
            self.update_block_storage(position, new)?;
            *update = Some((position, new));
        }
        self.check_reads()?;
        Ok(updates)
    }

    /// `ConnectionData.connectBlocks`, for a chunk with the blocks of 1.13
    pub(crate) fn connect_blocks(&mut self, server: ProtocolVersion, chunk: &mut OldChunk) -> Result<(), Error> {
        let (x, z) = (chunk.x << 4, chunk.z << 4);
        for section in 0..chunk.sections.len() {
            let Some(blocks) = blocks_of(chunk, section) else { continue };
            // Which ones they are doesn't change while they are connected
            let places: Vec<_> = blocks.places_of(BLOCKS_PER_SECTION, connects).collect();
            for place in places {
                let [in_x, in_y, in_z] = [place & 0xF, place >> 8 | section << 4, place >> 4 & 0xF].map(|it| it as i32);
                let position = BlockPosition { x: x.wrapping_add(in_x), y: in_y, z: z.wrapping_add(in_z) };
                let Some(state) = blocks_of(chunk, section).map(|it| it.id(place)).transpose()? else { continue };
                let new = Around { storage: self, chunk: Some(chunk) }.connect(server, position, state);
                self.check_reads()?;
                if new != state
                    && let Some(blocks) = blocks_of(chunk, section)
                {
                    blocks.set(BLOCKS_PER_SECTION, place, new)?;
                }
            }
        }
        Ok(())
    }

    /// `ConnectionData.storeBlocks`, after [Self::connect_blocks] and before [Self::update_neighbours]. What a whole chunk has nothing for stays.
    pub(crate) fn store_blocks(&mut self, chunk: &OldChunk) -> Result<(), Error> {
        for (y, section) in (0..).zip(&chunk.sections) {
            let Some(section) = section else { continue };
            if section.blocks.ids().iter().any(|it| is_welcome(*it)) {
                self.store_section(chunk.x, y, chunk.z, &section.blocks)?;
            } else if chunk.biomes.is_none() {
                self.unload_section(chunk.x, y, chunk.z);
            }
        }
        Ok(())
    }

    /// `NeighbourUpdater.updateChunkSectionNeighbours`: what changes in the chunks around a new section, in the order of the packets
    pub fn update_neighbours(
        &mut self,
        server: ProtocolVersion,
        chunk_x: i32,
        chunk_z: i32,
        section_y: i32,
    ) -> Result<Vec<NeighbourUpdate>, Error> {
        /// The blocks of the neighbour that can look at a block of the section: two rows, but only one at a corner
        fn rows(delta: i32, is_corner: bool) -> std::ops::Range<i32> {
            match (delta, is_corner) {
                (0, _) => 0..16,
                (1, true) => 0..1,
                (1, false) => 0..2,
                (_, true) => 15..16,
                (_, false) => 14..16,
            }
        }
        let mut updates = Vec::new();
        for (delta_x, delta_z) in [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)] {
            let is_corner = delta_x != 0 && delta_z != 0;
            let (chunk_x, chunk_z) = (chunk_x.wrapping_add(delta_x), chunk_z.wrapping_add(delta_z));
            if !self.has_connectable_blocks(chunk_x, section_y, chunk_z) {
                continue;
            }
            let mut records = Vec::new();
            for in_y in 0..16 {
                let y = (section_y << 4) + in_y;
                for in_x in rows(delta_x, is_corner) {
                    for in_z in rows(delta_z, is_corner) {
                        let position = BlockPosition { x: (chunk_x << 4) + in_x, y, z: (chunk_z << 4) + in_z };
                        let state = self.get(position);
                        if !connects(state) {
                            continue;
                        }
                        let new = self.connect(server, position, state);
                        if new != state {
                            // Java doesn't cut the height off either
                            records.push(BlockChange { x: in_x as u8, y: y as i16, z: in_z as u8, block: new });
                            self.update_block_storage(position, new)?;
                        }
                    }
                }
            }
            if !records.is_empty() {
                updates.push(NeighbourUpdate { chunk_x, chunk_z, records });
            }
        }
        self.check_reads()?;
        Ok(updates)
    }
}
