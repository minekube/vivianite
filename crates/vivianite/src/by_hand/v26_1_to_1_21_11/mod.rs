//! What enchantments ask for that a client before 26.1 can't read. Terms can be in each other, so none of them is copied to look into it.

use crate::Error;
use crate::java::{Tags, is_key};
use crate::key::strip_minecraft_namespace;
use crate::nbt::Compound;

// Instead of: RegistryDataRewriter26_1.isUnsupported/1 #a5cbb289
pub(crate) fn is_unsupported(term: &Compound) -> Result<bool, Error> {
    match strip_minecraft_namespace(&term.text_or("condition", "")) {
        "environment_attribute_check" => Ok(true),
        "value_check" | "random_chance" | "time_check" | "entity_scores" => has_new_number_provider(term),
        _ => Ok(false),
    }
}

/// A tag can't be nested deeper than it was read. Java doesn't look into lists.
// Instead of: RegistryDataRewriter26_1.hasNewNumberProvider/1 #39d802b4
pub(crate) fn has_new_number_provider(tag: &Compound) -> Result<bool, Error> {
    let of = tag.text("type");
    if is_key(of.as_deref(), "sum")? || is_key(of.as_deref(), "environment_attribute")? {
        return Ok(true);
    }
    for inside in tag.iter().filter_map(|(_, it)| it.as_compound()) {
        if has_new_number_provider(inside)? {
            return Ok(true);
        }
    }
    Ok(false)
}
