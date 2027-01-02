use super::Around;
use crate::ProtocolVersion;
use crate::data::connections::{Block, BlockKind, Connection};
use crate::data::tables::CONNECTIONS_1_13 as BLOCKS;
use crate::types::{BlockFace, BlockPosition};

use BlockFace::{BOTTOM, EAST, NORTH, SOUTH, TOP, WEST};

/// The order of the bits of a fence and of the stems
const SIDES: [BlockFace; 4] = [EAST, NORTH, SOUTH, WEST];

/// The bits of the detail of a door
const LOWER: u8 = 1;
const OPEN: u8 = 2;
const POWERED: u8 = 4;
const RIGHT_HINGE: u8 = 8;
/// Of a door and of a stair
const FACING: u8 = 0x30;
/// Of a stair
const BOTTOM_HALF: u8 = 1;

/// `BlockFace.values()[ordinal]` for the four sides
fn face(ordinal: u8) -> BlockFace {
    match ordinal {
        0 => NORTH,
        1 => SOUTH,
        2 => EAST,
        _ => WEST,
    }
}

fn has_kind(block: Option<Block>, kind: BlockKind) -> bool {
    block.is_some_and(|it| it.kind == kind)
}

fn is_lower_flower(block: Block) -> bool {
    block.kind == BlockKind::Flower && block.detail == 1
}

fn attaches(block: Option<Block>, connection: Connection, side: BlockFace, is_old_fence: bool) -> bool {
    let Some(attached) = block.and_then(|it| BLOCKS.attached(it)) else { return false };
    let faces = attached.faces.get(connection as usize).copied().unwrap_or(0);
    if is_old_fence && (attached.is_stair || attached.is_gate) {
        // To a gate they attached whichever way it stood
        return !attached.is_stair && faces != 0;
    }
    faces >> side.opposite() as u8 & 1 != 0
}

/// Each asks for the blocks around it in the order of Java, which [BlockConnectionStorage](super::BlockConnectionStorage) can tell
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/ConnectionHandler.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/BlockFaceConnections.java
impl Around<'_> {
    // Instead of: StairConnectionHandler.connect/4 #df48cd7f
    // Instead of: ChestConnectionHandler.connect/4 #9c5985c1
    // Instead of: DoorConnectionHandler.connect/4 #3a810115
    // Instead of: FireConnectionHandler.connect/4 #3106d5f7
    // Instead of: FlowerConnectionHandler.connect/4 #50b11175
    // Instead of: GlassConnectionHandler.getStates/3 #00a8fd39
    // Instead of: RedstoneConnectionHandler.connect/4 #3c61bd08
    // Instead of: SnowyGrassConnectionHandler.connect/4 #f31071d8
    // Instead of: TripwireConnectionHandler.connect/4 #4963709f
    // Instead of: VineConnectionHandler.connect/4 #4042e960
    // Instead of: WallConnectionHandler.getStates/1 #ccfb2e0d
    // Instead of: WallConnectionHandler.getStates/3 #5d19c4fc
    // Instead of: WallConnectionHandler.statesSize/0 #556f91c4
    /// `ConnectionData.connect`: the state that a block has between those that are around it
    pub fn connect(&mut self, server: ProtocolVersion, position: BlockPosition, state: i32) -> i32 {
        let Some(block) = BLOCKS.block(state) else { return state };
        let way = match block.kind {
            BlockKind::Stem => self.stem(position, block),
            BlockKind::Fence => Some(self.fence(server, position, block, Connection::Fence)),
            BlockKind::NetherFence => Some(self.fence(server, position, block, Connection::NetherFence)),
            BlockKind::Pane => Some(self.pane(server, position, block)),
            BlockKind::Wall => Some(self.wall(server, position, block)),
            BlockKind::ChorusPlant => Some(self.chorus_plant(position)),
            BlockKind::Chest => Some(self.chest(position, block)),
            BlockKind::Door => self.door(position, block),
            BlockKind::Redstone => Some(self.redstone(position, block)),
            BlockKind::Stair => Some(self.stair(position, block)),
            BlockKind::Flower => return self.flower(position, block).unwrap_or(state),
            BlockKind::Tripwire => Some(self.tripwire(position, block)),
            BlockKind::Grass => Some(self.grass(position)),
            BlockKind::Fire => Some(self.fire(position)),
            BlockKind::Snow
            | BlockKind::Fruit
            | BlockKind::None
            | BlockKind::ChorusFlower
            | BlockKind::EndStone
            | BlockKind::TripwireHook => None,
        };
        way.and_then(|it| BLOCKS.way(block, it)).unwrap_or(state)
    }

    fn block(&mut self, position: BlockPosition) -> Option<Block> {
        BLOCKS.block(self.get(position))
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/AbstractStempConnectionHandler.java
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/MelonConnectionHandler.java
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/PumpkinConnectionHandler.java
    fn stem(&mut self, position: BlockPosition, block: Block) -> Option<usize> {
        let has_fruit = |side: &BlockFace| self.block(position.relative(*side)).is_some_and(|it| block.has_fruit(it));
        SIDES.into_iter().find(has_fruit).map(|it| it as usize)
    }

    /// What fences see of another block: a stair as it will be
    fn block_beside_fence(&mut self, position: BlockPosition) -> i32 {
        let state = self.get(position);
        let stair = BLOCKS.block(state).filter(|it| it.kind == BlockKind::Stair);
        stair.and_then(|it| BLOCKS.way(it, self.stair(position, it))).unwrap_or(state)
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/AbstractFenceConnectionHandler.java
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/BasicFenceConnectionHandler.java
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/NetherFenceConnectionHandler.java
    fn fence(&mut self, server: ProtocolVersion, position: BlockPosition, block: Block, connection: Connection) -> usize {
        let is_old = server < ProtocolVersion::V1_12;
        let mut way = 0;
        for (bit, side) in SIDES.into_iter().enumerate() {
            let other = BLOCKS.block(self.block_beside_fence(position.relative(side)));
            let is_same = other.is_some_and(|it| it.place == block.place);
            if is_same || attaches(other, connection, side, is_old) {
                way |= 1 << bit;
            }
        }
        way
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/GlassConnectionHandler.java
    fn pane(&mut self, server: ProtocolVersion, position: BlockPosition, block: Block) -> usize {
        let way = self.fence(server, position, block, Connection::Pane);
        // One that stands alone was a cross until 1.8
        if way == 0 && server <= ProtocolVersion::V1_8 && server.is_known() { 0xF } else { way }
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/WallConnectionHandler.java
    fn wall(&mut self, server: ProtocolVersion, position: BlockPosition, block: Block) -> usize {
        let way = self.fence(server, position, block, Connection::Wall);
        let is_straight = way == 2 | 4 || way == 1 | 8;
        let has_post = !is_straight || self.block_beside_fence(position.relative(TOP)) != 0;
        way | usize::from(has_post) << 4
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/ChorusPlantConnectionHandler.java
    fn chorus_plant(&mut self, position: BlockPosition) -> usize {
        let mut way = 0;
        for (bit, side) in [EAST, NORTH, SOUTH, WEST, TOP, BOTTOM].into_iter().enumerate() {
            let other = BLOCKS.block(self.block_beside_fence(position.relative(side)));
            let connects = |it: Block| {
                matches!(it.kind, BlockKind::ChorusPlant | BlockKind::ChorusFlower) || side == BOTTOM && it.kind == BlockKind::EndStone
            };
            way |= usize::from(other.is_some_and(connects)) << bit;
        }
        way
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/ChestConnectionHandler.java
    fn chest(&mut self, position: BlockPosition, block: Block) -> usize {
        let facing = face(block.detail);
        // Which way it has to face so that the other one is at the side of the exception
        let sides = [(NORTH, WEST, 1, 2), (SOUTH, EAST, 1, 2), (WEST, NORTH, 2, 1), (EAST, SOUTH, 2, 1)];
        let is_beside = |it: &(BlockFace, _, _, _)| self.block(position.relative(it.0)).is_some_and(|it| it.place == block.place);
        let half = sides.into_iter().find(is_beside).map_or(0, |(_, of, then, or)| if facing == of { then } else { or });
        usize::from(block.detail) << 2 | half
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/DoorConnectionHandler.java
    fn door(&mut self, position: BlockPosition, block: Block) -> Option<usize> {
        let is_lower = block.detail & LOWER != 0;
        // Any door will do, also another lower half
        let other = self.block(position.relative(if is_lower { TOP } else { BOTTOM })).filter(|it| it.kind == BlockKind::Door)?;
        let (lower, upper) = if is_lower { (block, other) } else { (other, block) };
        Some((block.detail & LOWER | lower.detail & (OPEN | FACING) | upper.detail & (POWERED | RIGHT_HINGE)).into())
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/RedstoneConnectionHandler.java
    fn redstone(&mut self, position: BlockPosition, block: Block) -> usize {
        let mut way = usize::from(block.detail) * 81;
        for (side, weight) in SIDES.into_iter().zip([1, 3, 9, 27]) {
            way += self.redstone_to(position, side) * weight;
        }
        way
    }

    /// 0 for nothing, 1 for the side, 2 for up
    fn redstone_to(&mut self, position: BlockPosition, side: BlockFace) -> usize {
        let beside = position.relative(side);
        let other = self.block(beside);
        if attaches(other, Connection::Redstone, side, false) {
            return 1;
        }
        let mut goes_around = |to: BlockFace, corner: BlockPosition| {
            has_kind(self.block(beside.relative(to)), BlockKind::Redstone) && !self.block(corner).is_some_and(Block::occludes)
        };
        if goes_around(TOP, position.relative(TOP)) { 2 } else { goes_around(BOTTOM, beside).into() }
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/StairConnectionHandler.java
    fn stair(&mut self, position: BlockPosition, block: Block) -> usize {
        usize::from(block.detail & (BOTTOM_HALF | FACING)) | self.stair_shape(position, block) << 1
    }

    /// Straight, inner left, inner right, outer left, outer right
    fn stair_shape(&mut self, position: BlockPosition, stair: Block) -> usize {
        let facing = face(stair.detail >> 4);
        for (side, left) in [(facing, 3), (facing.opposite(), 1)] {
            let other = self.block(position.relative(side));
            let Some(other) = other.filter(|it| it.kind == BlockKind::Stair && (it.detail ^ stair.detail) & BOTTOM_HALF == 0) else {
                continue;
            };
            let other = face(other.detail >> 4);
            let free = if side == facing { other.opposite() } else { other };
            if facing.axis() != other.axis() && !self.is_continued(position.relative(free), stair) {
                return if other == anti_clockwise(facing) { left } else { left + 1 };
            }
        }
        0
    }

    /// `!checkOpposite`: whether there is a stair that faces the same way in the same half
    fn is_continued(&mut self, position: BlockPosition, stair: Block) -> bool {
        let is_same = |it: Block| it.kind == BlockKind::Stair && (it.detail ^ stair.detail) & (BOTTOM_HALF | FACING) == 0;
        self.block(position).is_some_and(is_same)
    }

    /// The upper half of the lower one below, as the server only says that it is an upper one
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/FlowerConnectionHandler.java
    fn flower(&mut self, position: BlockPosition, block: Block) -> Option<i32> {
        if is_lower_flower(block) {
            return None;
        }
        let below = self.block(position.relative(BOTTOM)).filter(|it| is_lower_flower(*it))?;
        BLOCKS.way(below, 0)
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/TripwireConnectionHandler.java
    fn tripwire(&mut self, position: BlockPosition, block: Block) -> usize {
        let mut way = usize::from(block.detail);
        for (bit, side) in SIDES.into_iter().enumerate() {
            let connects =
                |it: Block| it.kind == BlockKind::Tripwire || it.kind == BlockKind::TripwireHook && face(it.detail) == side.opposite();
            way |= usize::from(self.block(position.relative(side)).is_some_and(connects)) << (3 + bit);
        }
        way
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/SnowyGrassConnectionHandler.java
    fn grass(&mut self, position: BlockPosition) -> usize {
        has_kind(self.block(position.relative(TOP)), BlockKind::Snow).into()
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/blockconnections/FireConnectionHandler.java
    fn fire(&mut self, position: BlockPosition) -> usize {
        let mut way = 0;
        for (bit, side) in [EAST, NORTH, SOUTH, TOP, WEST].into_iter().enumerate() {
            way |= usize::from(self.block(position.relative(side)).is_some_and(Block::burns)) << bit;
        }
        way
    }
}

fn anti_clockwise(face: BlockFace) -> BlockFace {
    match face {
        NORTH => WEST,
        SOUTH => EAST,
        EAST => NORTH,
        WEST => SOUTH,
        TOP | BOTTOM => face,
    }
}
