//! Biomes, which are for cubes of 4 blocks since 1.15 and were for columns before

use crate::chunk::old::OldChunk;
use crate::version::ProtocolVersion;
use crate::{Context, Error};

/// How many cubes there are at the same height
const QUARTS: usize = 16;

// Instead of: WorldPacketRewriter1_15.register/1 LEVEL_CHUNK #f44fddc2
pub(crate) fn chunk(context: &mut Context<'_>, chunk: &mut OldChunk) -> Result<(), Error> {
    let Some(columns) = &mut chunk.biomes else { return Ok(()) };
    if context.route().client() >= ProtocolVersion::V26_4 {
        // It can have one for each column again
        columns.resize(QUARTS * 64, 0);
        return Ok(());
    }
    // The one in the middle of each
    let of_quart = |it: usize| columns.get((it / 4 * 4 + 2) * 16 + it % 4 * 4 + 2).copied().unwrap_or(0);
    let quarts: Vec<i32> = (0..QUARTS).map(of_quart).collect();
    *columns = quarts.repeat(64);
    Ok(())
}
