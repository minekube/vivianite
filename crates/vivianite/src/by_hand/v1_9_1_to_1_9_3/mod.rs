//! Block entities are in the chunk since 1.9.3
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_9_1to1_9_3/data/FakeTileEntities1_9_1.java

use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::{chunk_1_9_1, chunk_1_9_3};
use crate::nbt::{Compound, Tag};
use crate::{Context, Error, Wrapper};

/// The name of the block entity that the client needs for a block
fn entity_name(block: i32) -> Option<&'static str> {
    Some(match block {
        61 | 62 => "Furnace",
        54 | 146 => "Chest",
        130 => "EnderChest",
        84 => "RecordPlayer",
        23 => "Trap",
        158 => "Dropper",
        63 | 68 => "Sign",
        52 => "MobSpawner",
        25 => "Music",
        29 | 33 | 34 | 36 => "Piston",
        117 => "Cauldron",
        116 => "EnchantTable",
        119 | 120 => "Airportal",
        138 => "Beacon",
        144 => "Skull",
        151 | 178 => "DLDetector",
        154 => "Hopper",
        149 | 150 => "Comparator",
        140 => "FlowerPot",
        176 | 177 => "Banner",
        209 => "EndGateway",
        137 => "Control",
        _ => return None,
    })
}

// Instead of: Protocol1_9_1To1_9_3.registerPackets/0 LEVEL_CHUNK #30673b08
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let mut chunk = wrapper.read(chunk_1_9_1(environment))?;
    let (x, z) = (chunk.x << 4, chunk.z << 4);
    for (section_y, section) in (0..).zip(&chunk.sections) {
        let Some(section) = section else { continue };
        for place in section.blocks.places_of(BLOCKS_PER_SECTION, |it| entity_name(it >> 4).is_some()) {
            let [in_x, y, in_z] = [place & 0xF, place >> 8, place >> 4 & 0xF].map(|it| it as i32);
            let Some(name) = entity_name(section.blocks.id(place)? >> 4) else { continue };
            let mut tag = Compound::new();
            tag.put("id", Tag::String(name.into()));
            tag.put("x", Tag::Int(x.wrapping_add(in_x)));
            tag.put("y", Tag::Int(y + (section_y << 4)));
            tag.put("z", Tag::Int(z.wrapping_add(in_z)));
            chunk.block_entities.push(Some(tag));
        }
    }
    wrapper.write(chunk_1_9_3(environment), chunk);
    Ok(())
}
