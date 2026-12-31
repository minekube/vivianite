use crate::chunk::old::{CHUNK_1_16_2, SECTIONS, chunk_1_17, has_bit, trimmed};
use crate::chunk::{QUARTS_PER_SECTION, ceil_log2};
use crate::generated::v1_17_to_1_16_4::RULES;
use crate::java::{NULL, Tags, tag_to_int};
use crate::nbt::{Compound, Tag};
use crate::rewriter::block;
use crate::types::{BOOLEAN, BYTE_ARRAY_PRIMITIVE, LONG_ARRAY_PRIMITIVE, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};

/// How many sections are below the height of 0
fn below(context: &mut Context<'_>) -> usize {
    usize::try_from(-(context.world().min_y >> 4)).unwrap_or(0)
}

/// `count` bits from this one on
fn cut(mask: &[i64], from: usize, count: usize) -> i32 {
    (0..count).fold(0, |all, it| all | i32::from(has_bit(mask, from.saturating_add(it))) << it)
}

/// How many bits there are before `to` and not before `from`
fn count(mask: &[i64], from: usize, to: usize) -> i32 {
    (from..to.min(mask.len() * 64)).filter(|it| has_bit(mask, *it)).count() as i32
}

// Instead of: BlockItemPacketRewriter1_17.registerPackets/0 LIGHT_UPDATE #f6217708
pub(crate) fn light_update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    // One section above the world and one below it have light too
    const LIT: usize = SECTIONS + 2;
    wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(BOOLEAN)?;
    let from = below(context);
    let end = usize::try_from(context.world().sections.saturating_add(2)).unwrap_or(0);
    let of_sky = wrapper.read(LONG_ARRAY_PRIMITIVE)?;
    let of_blocks = wrapper.read(LONG_ARRAY_PRIMITIVE)?;
    wrapper.write(VAR_INT, cut(&of_sky, from, LIT));
    wrapper.write(VAR_INT, cut(&of_blocks, from, LIT));
    for _ in 0..2 {
        let mask = wrapper.read(LONG_ARRAY_PRIMITIVE)?;
        wrapper.write(VAR_INT, cut(&mask, from, LIT));
    }
    for mask in [of_sky, of_blocks] {
        let parts = wrapper.read(VAR_INT)?;
        let above = from.saturating_add(LIT);
        let [before, kept, after] = [count(&mask, 0, from), count(&mask, from, above), count(&mask, above, end)];
        for _ in 0..before {
            wrapper.read(BYTE_ARRAY_PRIMITIVE)?;
        }
        for _ in 0..kept {
            wrapper.passthrough(BYTE_ARRAY_PRIMITIVE)?;
        }
        for _ in before + kept..parts.max(before + kept + after) {
            wrapper.read(BYTE_ARRAY_PRIMITIVE)?;
        }
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_17.registerPackets/0 LEVEL_CHUNK #b315bfca
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const NO_WORLD: ErrorKind = ErrorKind::Malformed("a chunk without a world");
    let from = below(context);
    let (sections, min_y) = (context.world().sections, context.world().min_y);
    let height = usize::try_from(sections).ok().filter(|it| *it > 0).ok_or(NO_WORLD)?;
    let mut chunk = wrapper.read(&chunk_1_17(height))?;
    chunk.biomes = Some(part(&chunk.biomes.unwrap_or_default(), from * QUARTS_PER_SECTION, SECTIONS * QUARTS_PER_SECTION, &0)?);
    chunk.mask = trimmed(vec![cut(&chunk.mask, from, SECTIONS).into()]);
    chunk.sections = part(&chunk.sections, from, SECTIONS, &None)?;
    lower(chunk.height_tag.as_mut().ok_or(NULL)?, sections, min_y)?;
    block::handle_old_chunk(RULES, &mut chunk)?;
    if chunk.block_entities.iter().any(Option::is_none) {
        return Err(NULL.into());
    }
    chunk.block_entities.retain(|it| {
        let y = it.as_ref().and_then(|it| it.number_tag("y")).map(tag_to_int);
        y.is_none_or(|it| (0..256).contains(&it))
    });
    wrapper.write(CHUNK_1_16_2, chunk);
    Ok(())
}

/// `Arrays.copyOfRange`, which goes on beyond the end but doesn't begin there
fn part<T: Clone>(all: &[T], from: usize, count: usize, missing: &T) -> Result<Vec<T>, Error> {
    let mut part: Vec<T> = all.get(from..).ok_or(ErrorKind::Malformed("a world below its chunks"))?.iter().take(count).cloned().collect();
    part.resize(count, missing.clone());
    Ok(part)
}

/// Maps of heights begin at 0 again, with the 9 bits that are enough for them
fn lower(maps: &mut Compound, sections: i32, min_y: i32) -> Result<(), Error> {
    const COLUMNS: usize = 256;
    const BITS: u32 = 9;
    let bits = ceil_log2(sections.wrapping_shl(4).wrapping_add(1));
    let per_cell = 64_u32.checked_div(bits).ok_or(ErrorKind::Malformed("the height of a world"))?;
    for map in maps.iter_mut().map(|it| it.1) {
        let Tag::LongArray(cells) = map else { continue };
        let heights = cells.iter().flat_map(|cell| (0..per_cell).map(move |it| cell.cast_unsigned() >> (it * bits) & ((1 << bits) - 1)));
        let lowered = heights.take(COLUMNS).map(|it| (it as i32).wrapping_add(min_y).clamp(0, 255) as u64);
        let mut lowered: Vec<_> = lowered.collect();
        lowered.resize(COLUMNS, 0);
        let pack = |cell: &[u64]| cell.iter().rev().fold(0, |all, it| all << BITS | it).cast_signed();
        *map = Tag::LongArray(lowered.chunks((64 / BITS) as usize).map(pack).collect::<Vec<_>>().into());
    }
    Ok(())
}
