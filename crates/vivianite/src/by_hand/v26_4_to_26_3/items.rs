//! What of an item 26.3 doesn't know

use crate::by_hand::v26_3_to_26_4::items::{downgrade, upgrade};
use crate::generated::v26_4_to_26_3::RULES;
use crate::item::components::{DISPENSE_BEHAVIOR, TOOLTIP_DISPLAY1_21_5, TOOLTIP_DISPLAY26_4};
use crate::item::{Data, Item};
use crate::nbt::{Compound, Tag};
use crate::rewriter::item as items;
use crate::{Context, Error};

// Instead of: BlockItemPacketRewriter26_4.backupInconvertibleData/4 #ce3ca6c7
pub(crate) fn back_up(context: &mut Context<'_>, item: &mut Item, backup: &mut Compound) -> Result<(), Error> {
    items::back_up_mapped(RULES, context, item)?;
    if item.components.bytes(&TOOLTIP_DISPLAY26_4).is_some_and(|it| it.first() == Some(&0)) {
        backup.put("tooltip_display_split_lines", Tag::Byte(0));
    }
    if let Some(behavior) = item.components.bytes(&DISPENSE_BEHAVIOR).map(items::read_tag).transpose()?.flatten() {
        backup.put("dispense_behavior", behavior);
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter26_4.restoreBackupData/3 #396ac62b
pub(crate) fn restore(item: &mut Item, custom: &mut Compound) -> Result<(), Error> {
    let rules = RULES;
    let Some(Tag::Compound(backup)) = items::take(rules, custom, "backup") else { return Ok(()) };
    let ids = items::lookup(rules, false);
    if backup.contains("tooltip_display_split_lines") {
        if item.components.get(&TOOLTIP_DISPLAY1_21_5).is_some() {
            item.components.replace(&TOOLTIP_DISPLAY1_21_5, &TOOLTIP_DISPLAY26_4, ids, |data| {
                let mut bytes = vec![0];
                if let Data::Bytes(old) = data {
                    bytes.extend(old);
                }
                Ok(Data::Bytes(bytes))
            })?;
        } else if !item.components.has(&TOOLTIP_DISPLAY1_21_5) {
            item.components.set(&TOOLTIP_DISPLAY26_4, Data::Bytes(vec![0; 3]), ids);
        }
    }
    if let Some(behavior) = backup.get("dispense_behavior") {
        item.components.set(&DISPENSE_BEHAVIOR, items::tag_data(behavior)?, ids);
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter26_4.handleItemDataComponentsToClient/3 #1c7291ca
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    items::data_to_client(RULES, context, item)?;
    downgrade(RULES, item, items::lookup(RULES, true))
}

// Instead of: BlockItemPacketRewriter26_4.handleItemDataComponentsToServer/3 #e45e643f
pub(crate) fn to_server(_: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    items::data_to_server(RULES, item)?;
    upgrade(RULES, item, items::lookup(RULES, false))
}
