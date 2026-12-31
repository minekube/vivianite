//! Which blocks of 1.13 look different next to which others, made by `tools/data/connections.ts`, which does what Java does once when it starts

use super::{NONE, u16_at};

/// The handler that a block has in Java, or what a handler looks for
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    None,
    Stem,
    Fruit,
    Fence,
    NetherFence,
    Pane,
    Wall,
    ChorusPlant,
    ChorusFlower,
    EndStone,
    Chest,
    Door,
    Redstone,
    Stair,
    Flower,
    Tripwire,
    TripwireHook,
    Grass,
    Snow,
    Fire,
}

/// `BlockData.CONNECTION_TYPES`
#[derive(Debug, Clone, Copy)]
pub enum Connection {
    Fence,
    NetherFence,
    Pane,
    Wall,
    Redstone,
}

/// Which faces of a block others attach to
#[derive(Debug)]
pub struct Attached {
    /// For each [Connection] one bit for north, south, east and west
    pub faces: [u8; 5],
    /// Fences before 1.12 don't attach to stairs, `allFalseIfStairPre1_12`
    pub is_stair: bool,
}

/// All states of 1.13 with what the handlers know about them
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/BlockData.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/WrappedBlockData.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/data/BlockStates1_13.java
#[derive(Debug)]
pub struct Connections {
    /// Three bytes for each state: its place in `blocks`, what else of it counts, and its place in `attached` with [OCCLUDES] and [BURNS]
    pub states: &'static [u8],
    /// The kind of each block, and where its ways begin
    pub blocks: &'static [(BlockKind, u16)],
    pub attached: &'static [Attached],
    /// The state for each way in which a block can be connected, as `u16`
    pub ways: &'static [u8],
}

const NO_ATTACHMENT: u8 = 63;
const OCCLUDES: u8 = 64;
const BURNS: u8 = 128;

/// What is known about a state
#[derive(Debug, Clone, Copy)]
pub struct Block {
    pub kind: BlockKind,
    /// The same for all states of a block, and for no other one
    pub place: u8,
    /// What it is depends on the kind: which way it faces, its power, ...
    pub detail: u8,
    attached: u8,
    ways: u16,
}

impl Connections {
    /// `None` if there is no such state
    pub fn block(&self, state: i32) -> Option<Block> {
        let [place, detail, attached] = *self.states.as_chunks().0.get(usize::try_from(state).ok()?)?;
        let (kind, ways) = *self.blocks.get(usize::from(place))?;
        Some(Block { kind, place, detail, attached, ways })
    }

    /// The state that a block has when it is connected in this way
    pub fn way(&self, block: Block, way: usize) -> Option<i32> {
        u16_at(self.ways, usize::from(block.ways) + way).filter(|it| *it != NONE).map(i32::from)
    }

    /// `blockConnectionData.get`
    pub fn attached(&self, block: Block) -> Option<&'static Attached> {
        self.attached.get(usize::from(block.attached & NO_ATTACHMENT))
    }
}

impl Block {
    /// `connectionHandlerMap.containsKey`
    pub fn has_handler(self) -> bool {
        use BlockKind::{ChorusFlower, EndStone, None, TripwireHook};
        !matches!(self.kind, None | ChorusFlower | EndStone | TripwireHook)
    }

    /// `ConnectionData.isWelcome`
    pub fn is_welcome(self) -> bool {
        self.has_handler() || self.attached & NO_ATTACHMENT != NO_ATTACHMENT
    }

    /// Whether it hides a whole side of the block next to it, `OCCLUDING_STATES`
    pub fn occludes(self) -> bool {
        self.attached & OCCLUDES != 0
    }

    /// `FireConnectionHandler.FLAMMABLE_BLOCKS`
    pub fn burns(self) -> bool {
        self.attached & BURNS != 0
    }

    /// Whether a stem has this fruit
    pub fn has_fruit(self, fruit: Self) -> bool {
        fruit.kind == BlockKind::Fruit && fruit.ways == self.ways
    }
}
