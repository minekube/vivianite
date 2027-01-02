use std::collections::{HashMap, VecDeque};

use crate::chunk::{BLOCKS_PER_SECTION, Palette};
use crate::data::connections::Block;
use crate::data::tables::CONNECTIONS_1_13 as BLOCKS;
use crate::squeezed::Squeezed;
use crate::types::BlockPosition;
use crate::{Error, ErrorKind};

/// Which blocks stand where, in each section that has or had one that matters for connections. All others count as air.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/storage/BlockConnectionStorage.java
#[derive(Debug, Clone)]
pub struct BlockConnectionStorage {
    /// Where the section of a key is in `sections`
    places: HashMap<i64, usize>,
    sections: Vec<Section>,
    /// Of what the sections have on the heap
    bytes: usize,
    /// The section that was asked for last. As in Java it also says that the one with the key -1, at the blocks -16 to -1 of all three axes,
    /// isn't there as long as nobody has asked for another one since the last one was removed, even if it is.
    last: (i64, Option<usize>),
    /// The keys of those whose cells can be read, the one that is used least last. Some of them can be gone.
    open: VecDeque<i64>,
    /// A ring of the last places that the client has changed on its own
    modified: [Option<BlockPosition>; 5],
    next_modified: usize,
    /// Somebody has asked for a block whose palette doesn't have it. Java can't go on then.
    pub(super) has_read_nothing: bool,
}

impl Default for BlockConnectionStorage {
    fn default() -> Self {
        Self {
            places: HashMap::new(),
            sections: Vec::new(),
            bytes: 0,
            last: NO_SECTION,
            open: VecDeque::new(),
            modified: [None; 5],
            next_modified: 0,
            has_read_nothing: false,
        }
    }
}

/// What is kept for a block whose palette doesn't have it
const NOTHING: u16 = u16::MAX;

const NO_SECTION: (i64, Option<usize>) = (-1, None);

/// The first block of a section
fn first_of(chunk_x: i32, section_y: i32, chunk_z: i32) -> BlockPosition {
    BlockPosition { x: chunk_x << 4, y: section_y << 4, z: chunk_z << 4 }
}

/// `getChunkSectionIndex`
fn key_of(BlockPosition { x, y, z }: BlockPosition) -> i64 {
    let part = |it: i32, mask: i64| i64::from(it >> 4) & mask;
    part(x, 0x3FF_FFFF) << 38 | part(y, 0xFFF) << 26 | part(z, 0x3FF_FFFF)
}

/// `ChunkSection.index`
pub(in super::super) fn place_of(BlockPosition { x, y, z }: BlockPosition) -> usize {
    ((y & 0xF) << 8 | (z & 0xF) << 4 | x & 0xF) as usize
}

impl BlockConnectionStorage {
    /// A server that sends all that it can has 67,600 of them
    const MAX_SECTIONS: usize = 1 << 17;
    /// A section has 2 KiB with up to 16 different states, and 8 KiB at most. Packed it is about a third.
    const MAX_BYTES: usize = 128 << 20;
    /// A chunk and those around it are looked at together, from one section to the next
    const MAX_OPEN: usize = 8;

    /// Before a section is looked at. The one that nobody has looked at for the longest time is packed then.
    fn open(&mut self, place: usize) {
        let Some(section) = self.sections.get_mut(place) else { return };
        let key = section.key;
        if self.open.front() == Some(&key) {
            return;
        }
        let before = section.bytes();
        section.open();
        self.bytes = (self.bytes + section.bytes()).saturating_sub(before);
        self.open.retain(|it| *it != key);
        self.open.push_front(key);
        while self.open.len() > Self::MAX_OPEN {
            let oldest = self.open.pop_back().and_then(|it| self.places.get(&it)).copied();
            if let Some(oldest) = oldest.and_then(|it| self.sections.get_mut(it)) {
                let before = oldest.bytes();
                oldest.close();
                self.bytes = (self.bytes + oldest.bytes()).saturating_sub(before);
            }
        }
    }

    /// `getSection`
    fn find(&mut self, key: i64) -> Option<usize> {
        if self.last.0 != key {
            self.last = (key, self.places.get(&key).copied());
        }
        self.last.1
    }

    /// Puts a section where there is none, or in place of the one that is there
    fn put(&mut self, section: Section) -> Result<usize, Error> {
        let key = section.key;
        self.bytes += section.bytes();
        let known = self.places.get(&key).copied();
        let place = if let Some(place) = known
            && let Some(old) = self.sections.get_mut(place)
        {
            self.bytes = self.bytes.saturating_sub(old.bytes());
            *old = section;
            place
        } else {
            if self.sections.len() >= Self::MAX_SECTIONS {
                return Err(ErrorKind::Limit("sections with blocks that connect").into());
            }
            self.sections.push(section);
            self.places.insert(key, self.sections.len() - 1);
            self.sections.len() - 1
        };
        if self.last.0 == key {
            self.last.1 = Some(place);
        }
        self.open(place);
        self.check_bytes()?;
        Ok(place)
    }

    fn check_bytes(&self) -> Result<(), Error> {
        if self.bytes > Self::MAX_BYTES { Err(ErrorKind::Limit("blocks that connect").into()) } else { Ok(()) }
    }

    fn set(&mut self, section: usize, place: usize, state: u16) -> Result<(), Error> {
        self.open(section);
        let Some(section) = self.sections.get_mut(section) else { return Ok(()) };
        let before = section.bytes();
        section.set(place, state);
        self.bytes = (self.bytes + section.bytes()).saturating_sub(before);
        self.check_bytes()
    }

    /// The state must be [welcome](Block::is_welcome)
    fn store(&mut self, position: BlockPosition, state: i32) -> Result<(), Error> {
        let key = key_of(position);
        let section = match self.find(key) {
            Some(it) => it,
            None => self.put(Section::new(key))?,
        };
        self.set(section, place_of(position), state as u16)
    }

    fn remove(&mut self, position: BlockPosition) -> Result<(), Error> {
        match self.find(key_of(position)) {
            Some(section) => self.set(section, place_of(position), 0),
            None => Ok(()),
        }
    }

    fn remove_section(&mut self, key: i64) {
        if self.last.0 == key {
            self.last = NO_SECTION;
        }
        let Some(place) = self.places.remove(&key) else { return };
        self.bytes = self.bytes.saturating_sub(self.sections.swap_remove(place).bytes());
        if let Some(moved) = self.sections.get(place) {
            self.places.insert(moved.key, place);
            if self.last.0 == moved.key && self.last.1.is_some() {
                self.last.1 = Some(place);
            }
        }
    }

    /// `ConnectionData.blockConnectionProvider.getBlockData`
    pub fn get(&mut self, position: BlockPosition) -> i32 {
        let Some(section) = self.find(key_of(position)) else { return 0 };
        self.open(section);
        match self.sections.get(section).map_or(0, |it| it.get(place_of(position))) {
            NOTHING => {
                self.has_read_nothing = true;
                0
            }
            state => state.into(),
        }
    }

    /// After something has read blocks
    pub(super) fn check_reads(&self) -> Result<(), Error> {
        if self.has_read_nothing { Err(ErrorKind::Malformed("an index of a palette").into()) } else { Ok(()) }
    }

    /// `ConnectionData.updateBlockStorage`
    pub fn update_block_storage(&mut self, position: BlockPosition, state: i32) -> Result<(), Error> {
        self.check_reads()?;
        if BLOCKS.block(state).is_some_and(Block::is_welcome) { self.store(position, state) } else { self.remove(position) }
    }

    /// `storeSection`: all blocks of a section, in place of those that were there
    pub(super) fn store_section(&mut self, chunk_x: i32, section_y: i32, chunk_z: i32, blocks: &Palette) -> Result<(), Error> {
        let mut states = [0; BLOCKS_PER_SECTION];
        for (place, state) in states.iter_mut().enumerate() {
            *state = blocks.id(place).ok().and_then(|it| u16::try_from(it).ok()).unwrap_or(NOTHING);
        }
        self.put(Section::of(key_of(first_of(chunk_x, section_y, chunk_z)), &states)).map(|_| ())
    }

    /// Whether a section can have blocks with a handler, which also is so if it had them
    pub(super) fn has_connectable_blocks(&mut self, chunk_x: i32, section_y: i32, chunk_z: i32) -> bool {
        let section = self.find(key_of(first_of(chunk_x, section_y, chunk_z))).and_then(|it| self.sections.get(it));
        section.is_some_and(|it| it.states.is_empty() || it.states.iter().any(|it| super::connects((*it).into())))
    }

    /// `ConnectionData.markModified`
    pub fn mark_modified(&mut self, position: BlockPosition) {
        if self.modified.contains(&Some(position)) {
            return;
        }
        if let Some(oldest) = self.modified.get_mut(self.next_modified) {
            *oldest = Some(position);
        }
        self.next_modified = (self.next_modified + 1) % self.modified.len();
    }

    /// Whether the client may know something else than the server about the blocks around a place
    pub(super) fn recently_modified(&self, position: BlockPosition) -> bool {
        // The largest distance has no positive number in Java either
        let distance = |a: i32, b: i32| a.wrapping_sub(b).wrapping_abs();
        self.modified
            .iter()
            .flatten()
            .any(|it| distance(position.x, it.x).wrapping_add(distance(position.y, it.y)).wrapping_add(distance(position.z, it.z)) <= 2)
    }

    /// `ConnectionData.clearBlockStorage`
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// `ConnectionData.blockConnectionProvider.unloadChunk`
    pub fn unload_chunk(&mut self, x: i32, z: i32) {
        (0..16).for_each(|y| self.unload_section(x, y, z));
    }

    /// `ConnectionData.blockConnectionProvider.unloadChunkSection`
    pub fn unload_section(&mut self, chunk_x: i32, section_y: i32, chunk_z: i32) {
        self.remove_section(key_of(first_of(chunk_x, section_y, chunk_z)));
    }

    /// How many sections there are, and the bytes that they need
    pub fn size(&self) -> (usize, usize) {
        (self.sections.len(), self.bytes + self.sections.capacity() * size_of::<Section>())
    }
}

/// The states of 16 blocks in each direction. Java has 8 KiB for each of them, here most have 2 KiB: a number for each block with as few bits as
/// the different states need, in steps of 1, 2, 4, 8 and 16.
#[derive(Debug, Clone)]
struct Section {
    key: i64,
    /// Empty if the cells are the states themselves
    states: Vec<u16>,
    cells: Box<[u16]>,
    /// The same cells while they are as they were when somebody last packed them. Without cells this is all there is of them.
    packed: Option<Squeezed>,
    /// How many of them each block has. With none all blocks are the first state.
    bits: u32,
    /// How many blocks aren't air. Without any there are no cells, but the section stays as in Java.
    filled: u16,
}

impl Section {
    const MAX_BITS: u32 = 16;

    fn new(key: i64) -> Self {
        Self { key, states: vec![0], cells: Box::default(), packed: None, bits: 0, filled: 0 }
    }

    /// One that has just been filled
    fn of(key: i64, all: &[u16; BLOCKS_PER_SECTION]) -> Self {
        let mut section = Self::new(key);
        section.filled = all.iter().filter(|it| **it != 0).count() as u16;
        let mut values = [0; BLOCKS_PER_SECTION];
        // The same state often stands beside itself
        let mut last = (0, 0);
        for (state, value) in all.iter().zip(&mut values) {
            if *state != last.0 {
                let known = section.states.iter().position(|it| it == state);
                last = (*state, known.unwrap_or(section.states.len()) as u16);
                if known.is_none() {
                    section.states.push(*state);
                }
                if section.states.len() > MOST_STATES {
                    section.states = Vec::new();
                    section.pack(Self::MAX_BITS, all);
                    return section;
                }
            }
            *value = last.1;
        }
        section.pack(bits_for(section.states.len()), &values);
        section
    }

    fn bytes(&self) -> usize {
        (self.states.capacity() + self.cells.len()) * size_of::<u16>() + self.packed.as_ref().map_or(0, Squeezed::len)
    }

    fn open(&mut self) {
        // What we have packed can always be unpacked
        if self.cells.is_empty()
            && let Some(Ok(bytes)) = self.packed.as_ref().map(Squeezed::bytes)
        {
            self.cells = bytes.as_chunks().0.iter().map(|it| u16::from_le_bytes(*it)).collect();
        }
    }

    fn close(&mut self) {
        if self.packed.is_none() && !self.cells.is_empty() {
            let bytes = self.cells.iter().flat_map(|it| it.to_le_bytes()).collect::<Vec<_>>();
            self.packed = Some(Squeezed::new(&bytes));
        }
        self.cells = Box::default();
        self.states.shrink_to_fit();
    }

    /// Writes all cells anew
    fn pack(&mut self, bits: u32, values: &[u16; BLOCKS_PER_SECTION]) {
        self.bits = bits;
        let per_cell = (16_u32.checked_div(bits).unwrap_or(0) as usize).max(1);
        let cell = |values: &[u16]| values.iter().rev().fold(0, |cell: u16, it| cell.checked_shl(bits).unwrap_or(0) | it);
        self.cells = if bits == 0 { Box::default() } else { values.chunks(per_cell).map(cell).collect() };
    }

    fn cell(&self, place: usize) -> (usize, usize, u16) {
        let bit = place * self.bits as usize;
        (bit / 16, bit % 16, ((1_u32 << self.bits) - 1) as u16)
    }

    fn put(&mut self, place: usize, value: u16) {
        let (cell, shift, mask) = self.cell(place);
        if let Some(cell) = self.cells.get_mut(cell) {
            *cell = *cell & !(mask << shift) | value << shift;
        }
    }

    fn value(&self, place: usize) -> u16 {
        let (cell, shift, mask) = self.cell(place);
        self.cells.get(cell).map_or(0, |it| it >> shift & mask)
    }

    fn get(&self, place: usize) -> u16 {
        let value = self.value(place);
        if self.states.is_empty() { value } else { self.states.get(usize::from(value)).copied().unwrap_or(0) }
    }

    /// `setBlockAt`, of a section that is open
    fn set(&mut self, place: usize, state: u16) {
        let old = self.get(place);
        if old == state {
            return;
        }
        self.packed = None;
        self.filled = (self.filled + u16::from(old == 0)).saturating_sub(u16::from(state == 0));
        if self.filled == 0 {
            (self.states, self.cells, self.bits) = (vec![0], Box::default(), 0);
            return;
        }
        let mut value = self.value_of(state);
        if value.is_none() {
            self.make_space();
            value = self.value_of(state);
        }
        self.put(place, value.unwrap_or(0));
    }

    /// The number of a state, a new one if there is space for it
    fn value_of(&mut self, state: u16) -> Option<u16> {
        if self.states.is_empty() {
            return Some(state);
        }
        let known = self.states.iter().position(|it| *it == state);
        if known.is_none() && self.states.len() < 1 << self.bits {
            self.states.push(state);
            return Some(self.states.len() as u16 - 1);
        }
        known.map(|it| it as u16)
    }

    /// Forgets the states that no block has any more. At least a quarter is free then, so that this isn't needed for each new one.
    fn make_space(&mut self) {
        if self.bits == 0 {
            self.pack(1, &[0; BLOCKS_PER_SECTION]);
            return;
        }
        let mut values = [0; BLOCKS_PER_SECTION];
        let mut is_used = [false; MOST_STATES];
        for (place, value) in values.iter_mut().enumerate() {
            *value = self.value(place);
            if let Some(it) = is_used.get_mut(usize::from(*value)) {
                *it = true;
            }
        }
        let old = std::mem::take(&mut self.states);
        let used = is_used.iter().filter(|it| **it).count();
        let bits = bits_for((used + 1).max((used * 4).div_ceil(3)));
        let mut new_values = [0; MOST_STATES];
        for ((state, is_used), new) in old.into_iter().zip(is_used).zip(&mut new_values) {
            if bits == Self::MAX_BITS {
                *new = state;
            } else if is_used {
                *new = self.states.len() as u16;
                self.states.push(state);
            }
        }
        values.iter_mut().for_each(|it| *it = new_values.get(usize::from(*it)).copied().unwrap_or(0));
        self.pack(bits, &values);
    }
}

/// With more of them the cells are the states themselves
const MOST_STATES: usize = 256;

fn bits_for(states: usize) -> u32 {
    [0, 1, 2, 4, 8].into_iter().find(|bits| states <= 1 << bits).unwrap_or(Section::MAX_BITS)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// Against plain lists, as Java has them, with more sections than stay open
    #[test]
    fn states_stay_where_they_are() {
        let states = (0..8600).filter(|it| BLOCKS.block(*it).is_some_and(Block::is_welcome)).collect::<Vec<_>>();
        let mut random = 7_u32;
        let mut next = |most: usize| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 8) as usize % most
        };
        let (mut storage, mut expected) = (BlockConnectionStorage::default(), HashMap::new());
        for step in 0..60_000 {
            let position = BlockPosition { x: next(64) as i32, y: next(32) as i32, z: next(16) as i32 };
            let state = if next(4) == 0 { 0 } else { states[next([1, 3, 17, 400][step / 15_000])] };
            storage.update_block_storage(position, state).unwrap();
            expected.insert((position.x, position.y, position.z), state);
        }
        for ((x, y, z), state) in expected {
            assert_eq!(storage.get(BlockPosition { x, y, z }), state);
        }
        assert!(storage.sections.iter().filter(|it| !it.cells.is_empty()).count() <= BlockConnectionStorage::MAX_OPEN);
        assert_eq!(storage.bytes, storage.sections.iter().map(Section::bytes).sum::<usize>());
    }
}
