//! What of an item 26.3 doesn't know
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4to26_3/rewriter/BlockItemPacketRewriter26_4.java

use crate::Error;
use crate::item::components::{DISPENSE_BEHAVIOR, TOOLTIP_DISPLAY1_21_5, TOOLTIP_DISPLAY26_4};
use crate::item::{Data, Item};
use crate::nbt::{Compound, Tag};
use crate::protocols::v26_3_to_26_4::items::{downgrade, upgrade};
use crate::rewriter::{Rules, item as items};

pub(super) fn back_up(item: &Item, backup: &mut Compound) -> Result<(), Error> {
    if item.components.bytes(&TOOLTIP_DISPLAY26_4).is_some_and(|it| it.first() == Some(&0)) {
        backup.put("tooltip_display_split_lines", Tag::Byte(0));
    }
    if let Some(behavior) = item.components.bytes(&DISPENSE_BEHAVIOR).map(items::read_tag).transpose()?.flatten() {
        backup.put("dispense_behavior", behavior);
    }
    Ok(())
}

pub(super) fn restore(rules: Rules, item: &mut Item, custom: &mut Compound) -> Result<(), Error> {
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

pub(super) fn to_client(rules: Rules, item: &mut Item) -> Result<(), Error> {
    items::data_to_client(rules, item)?;
    downgrade(rules, item, items::lookup(rules, true))
}

pub(super) fn to_server(rules: Rules, item: &mut Item) -> Result<(), Error> {
    items::data_to_server(rules, item)?;
    upgrade(rules, item, items::lookup(rules, false))
}
