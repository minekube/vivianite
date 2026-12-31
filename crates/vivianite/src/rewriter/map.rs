// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/MapColorRewriter.java

use crate::types::{BYTE, BYTE_ARRAY_PRIMITIVE, OPTIONAL_COMPONENT, UNSIGNED_BYTE, VAR_INT};
use crate::{Error, Wrapper};

/// Gives the colors of a map other ones, where `change` doesn't say -1
pub(crate) fn change_colors(wrapper: &mut Wrapper<'_>, icons: i32, change: impl Fn(i32) -> Result<i32, Error>) -> Result<(), Error> {
    for _ in 0..icons {
        wrapper.passthrough(VAR_INT)?; // Type
        for _ in 0..3 {
            wrapper.passthrough(BYTE)?; // Place and direction
        }
        wrapper.passthrough(OPTIONAL_COMPONENT)?;
    }
    if *wrapper.passthrough(UNSIGNED_BYTE)? < 1 {
        return Ok(());
    }
    for _ in 0..3 {
        wrapper.passthrough(UNSIGNED_BYTE)?; // Rows, and where they begin
    }
    for color in wrapper.passthrough(BYTE_ARRAY_PRIMITIVE)? {
        let new = change((*color).into())?;
        if new != -1 {
            *color = new as u8;
        }
    }
    Ok(())
}
