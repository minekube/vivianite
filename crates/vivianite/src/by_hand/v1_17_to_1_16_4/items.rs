use crate::generated::v1_17_1_to_1_17::protocol_storables1_17_1::ProtocolStorables1_17_1;
use crate::generated::v1_17_to_1_16_4::RULES;
use crate::generated::v1_17_to_1_16_4::protocol_storables1_17::ProtocolStorables1_17;
use crate::rewriter::item;
use crate::types::{BYTE, SHORT, VAR_INT};
use crate::version_types::OPTIONAL_ITEM1_13_2;
use crate::{Context, Error, Wrapper};

const PICKUP: i32 = 0;
const DRAG: i32 = 5;
const OUTSIDE: i16 = -999;

/// Clients say since 1.17 what is at the mouse after a click and not what they have clicked on, which has to be guessed here
// Instead of: BlockItemPacketRewriter1_17.registerPackets/0 CONTAINER_CLICK #03f5f2b9
pub(crate) fn container_click(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let container = *wrapper.passthrough(BYTE)?;
    let slot = *wrapper.passthrough(SHORT)?;
    let button = *wrapper.passthrough(BYTE)?;
    wrapper.read(SHORT)?; // The number of the click
    let mode = *wrapper.passthrough(VAR_INT)?;
    let mut clicked = wrapper.read(&OPTIONAL_ITEM1_13_2)?;
    if let Some(clicked) = &mut clicked {
        item::to_server(RULES, context, clicked)?;
    }
    // With the slot as empty the server finds out what is another way there, and tells the client
    let changed = i32::from(slot >= 0 && clicked.is_some());
    wrapper.write(VAR_INT, changed);
    if changed != 0 {
        wrapper.write(SHORT, slot);
        wrapper.write(&OPTIONAL_ITEM1_13_2, None);
    }
    // More slots change by the others, so all of them have to be sent again, which the wrong state does
    if mode != PICKUP && context.takes_part("Protocol1_17_1To1_17") {
        let storables = context.storage_of::<ProtocolStorables1_17_1>("Protocol1_17_1To1_17")?;
        storables.inventory_state_ids.set(container.into(), -1);
    }
    let last = &mut context.storage::<ProtocolStorables1_17>()?.player_last_cursor_item.last_cursor_item;
    match (mode, button, &clicked) {
        (PICKUP, 0, Some(clicked)) => *last = Some(clicked.clone()),
        (PICKUP, 1, Some(clicked)) => {
            // Half of it, if there was nothing at the mouse
            let amount = if last.is_some() { clicked.amount } else { clicked.amount.wrapping_add(1) / 2 };
            last.insert(clicked.clone()).amount = amount;
        }
        (DRAG, 0 | 4, _) if slot == OUTSIDE => {}
        _ => *last = None,
    }
    let carried = last.clone().or(clicked);
    wrapper.write(&OPTIONAL_ITEM1_13_2, carried);
    Ok(())
}
