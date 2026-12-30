use crate::item::components::CONSUMABLE1_21_2;
use crate::item::{Data, Item};
use crate::types::{BOOLEAN, FLOAT, Holder, SOUND_EVENT, SoundEvent, Type, VAR_INT};
use crate::{Context, Error, ProtocolVersion};

/// `ItemUseAnimation` of blocking
const BLOCKS: i32 = 3;

/// A sword can be "eaten", with the arm of somebody who blocks and for so long that nobody gets to the end of it
// Instead of: BlockItemPacketRewriter1_21_4.appendItemDataFixComponents/2 #e2e7a100
pub(crate) fn add_blocking(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if context.route().server() > ProtocolVersion::V1_8 || !matches!(item.id, 849 | 854 | 859 | 864 | 869) {
        return Ok(());
    }
    let mut bytes = Vec::new();
    FLOAT.write(&mut bytes, &3600.0)?;
    VAR_INT.write(&mut bytes, &BLOCKS)?;
    let silence = SoundEvent { identifier: "minecraft:intentionally_empty".to_owned(), fixed_range: None };
    SOUND_EVENT.write(&mut bytes, &Holder::Direct(silence))?;
    BOOLEAN.write(&mut bytes, &false)?;
    VAR_INT.write(&mut bytes, &0)?; // No effects
    item.components.set(&CONSUMABLE1_21_2, Data::Bytes(bytes), item.components.lookup());
    Ok(())
}
