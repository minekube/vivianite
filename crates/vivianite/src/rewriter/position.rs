//! Where the entities are, for clients that have to be told or asked something about it.
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityPositionStorage.java
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityPositionHandler.java

use crate::Error;
use crate::connection::Context;
use crate::types::{DOUBLE, VAR_INT};
use crate::wrapper::Wrapper;

/// Noted of an entity
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Position {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) z: f64,
}

impl Position {
    pub(crate) fn add(&mut self, x: f64, y: f64, z: f64) {
        self.x += x;
        self.y += y;
        self.z += z;
    }
}

/// Notes the position that the packet has as its first numbers
pub(crate) fn cache_from(wrapper: &Wrapper<'_>, context: &mut Context<'_>, create: bool, relative: bool) -> Result<(), Error> {
    let at = Position { x: *wrapper.get(DOUBLE, 0)?, y: *wrapper.get(DOUBLE, 1)?, z: *wrapper.get(DOUBLE, 2)? };
    cache(context, *wrapper.get(VAR_INT, 0)?, at, create, relative);
    Ok(())
}

/// Entities that nobody knows, or whose position nobody knows, are left alone
pub(crate) fn cache(context: &mut Context<'_>, entity: i32, at: Position, create: bool, relative: bool) {
    if create {
        // One that was made just now is at 0
        context.set_note(entity, at);
    } else if let Some(position) = context.note::<Position>(entity) {
        if relative {
            position.add(at.x, at.y, at.z);
        } else {
            *position = at;
        }
    }
}
