//! What the generator can't translate of the step from 1.7.6 to 1.7.2

use crate::item::Item;
use crate::java::{self, Tags};
use crate::nbt::Tag;
use crate::types::{BYTE, SHORT, STRING};
use crate::{Context, Error, Wrapper};

/// Members of teams can have 16 characters, and then two of them can have the same name
// Instead of: Protocol1_7_6_10To1_7_2_5.registerPackets/0 SET_PLAYER_TEAM #68595780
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

const PLAYER_HEAD: i32 = 397;
const OWNER: &str = "SkullOwner";
/// Where the profile of the server is kept
const OLD_OWNER: &str = "VV|Protocol1_7_6_10To1_7_2_5|SkullOwner";

/// Heads have a whole profile since 1.7.6, and only a name before
// Instead of: Protocol1_7_6_10To1_7_2_5.handleItemToClient/1 #a5155f82
pub(crate) fn to_client(item: Option<&mut Item>) -> Result<(), Error> {
    let Some(tag) = item.filter(|it| it.id == PLAYER_HEAD).and_then(|it| it.tag.as_mut()) else { return Ok(()) };
    let Some(owner) = tag.compound(OWNER) else { return Ok(()) };
    let Some(name) = owner.text_tag("Name").cloned() else { return Ok(()) };
    let owner = owner.clone();
    tag.put(OLD_OWNER, Tag::Compound(owner));
    tag.put(OWNER, Tag::String(name));
    Ok(())
}

// Instead of: Protocol1_7_6_10To1_7_2_5.handleItemToServer/1 #d85b2dd1
pub(crate) fn to_server(item: Option<&mut Item>) -> Result<(), Error> {
    let Some(tag) = item.and_then(|it| it.tag.as_mut()) else { return Ok(()) };
    if tag.compound(OLD_OWNER).is_some()
        && let Some(owner) = tag.remove(OLD_OWNER)
    {
        tag.put(OWNER, owner);
    }
    Ok(())
}
