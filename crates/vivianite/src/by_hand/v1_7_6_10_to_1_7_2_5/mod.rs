//! What the generator can't translate of the step from 1.7.6 to 1.7.2

use crate::java;
use crate::types::{BYTE, SHORT, STRING};
use crate::{Context, Error, Wrapper};

/// Members of teams can have 16 characters, and then two of them can have the same name
// Instead of: Protocol1_7_6_10To1_7_2_5.registerPackets/0 SET_PLAYER_TEAM #e793a7c6
pub(crate) fn team(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    const NEW: i8 = 0;
    const CHANGED: i8 = 2;
    const MORE_MEMBERS: i8 = 3;
    const LESS_MEMBERS: i8 = 4;
    wrapper.passthrough(STRING)?;
    let mode = *wrapper.passthrough(BYTE)?;
    if matches!(mode, NEW | CHANGED) {
        (0..3).try_for_each(|_| wrapper.passthrough(STRING).map(drop))?;
        wrapper.passthrough(BYTE)?;
    }
    if matches!(mode, NEW | MORE_MEMBERS | LESS_MEMBERS) {
        let mut names = java::Set::default();
        let mut in_order = Vec::new();
        for _ in 0..wrapper.read(SHORT)? {
            let mut name = wrapper.read(STRING)?;
            if java::length(&name) > 16 {
                name = java::substring(&name, 0, Some(16))?;
            }
            if names.add(name.clone())? {
                in_order.push(name);
            }
        }
        wrapper.write(SHORT, in_order.len() as i16);
        in_order.into_iter().for_each(|it| wrapper.write(STRING, it));
    }
    Ok(())
}
