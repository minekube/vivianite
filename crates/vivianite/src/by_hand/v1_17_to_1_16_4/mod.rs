//! Worlds are cut to the 16 sections that clients have until 1.16.4

pub(crate) mod chunks;
pub(crate) mod items;

use std::collections::HashMap;

use crate::generated::v1_17_to_1_16_4::RULES;
use crate::key::strip_minecraft_namespace;
use crate::rewriter::tag::{self, RegistryType};
use crate::types::{STRING, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, Wrapper};

/// Clients know only four kinds of tags, in this order
// Instead of: Protocol1_17To1_16_4.registerPackets/0 UPDATE_TAGS #6157d9f2
pub(crate) fn update_tags(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    use RegistryType::{Block, Entity, Fluid, Item};
    let mut registries = HashMap::new();
    for _ in 0..wrapper.read(VAR_INT)? {
        let registry = wrapper.read(STRING)?;
        let mut tags = Vec::new();
        for _ in 0..wrapper.read(VAR_INT)? {
            tags.push((wrapper.read(STRING)?, wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?));
        }
        registries.insert(strip_minecraft_namespace(&registry).to_owned(), tags);
    }
    for (of, name) in [(Block, "block"), (Item, "item"), (Fluid, "fluid"), (Entity, "entity_type")] {
        let tags = registries.remove(name).unwrap_or_default();
        let rewrite = tag::rewrite(RULES, of);
        wrapper.write(VAR_INT, tags.len() as i32);
        for (name, mut ids) in tags {
            if let Some(rewrite) = &rewrite {
                ids = ids.into_iter().filter_map(rewrite).filter(|it| *it != -1).collect();
            }
            wrapper.write(STRING, name);
            wrapper.write(VAR_INT_ARRAY_PRIMITIVE, ids);
        }
    }
    Ok(())
}
