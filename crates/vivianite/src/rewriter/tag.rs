// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/TagRewriter.java

use super::{Rules, changes_ids};
use crate::data::TagTable;
use crate::key::strip_minecraft_namespace;
use crate::types::{STRING, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Error, ErrorKind, Wrapper};
use std::collections::HashSet;

/// In the order in which their new tags are added
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/RegistryType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegistryType {
    Block,
    Item,
    Fluid,
    Entity,
    GameEvent,
    Enchantment,
    DamageType,
    BannerPattern,
}

impl RegistryType {
    const ALL: [(Self, &str); 8] = [
        (Self::Block, "block"),
        (Self::Item, "item"),
        (Self::Fluid, "fluid"),
        (Self::Entity, "entity_type"),
        (Self::GameEvent, "game_event"),
        (Self::Enchantment, "enchantment"),
        (Self::DamageType, "damage_type"),
        (Self::BannerPattern, "banner_pattern"),
    ];
}

type Rewrite = Box<dyn Fn(i32) -> Option<i32>>;

fn rewrite(rules: Rules, of: RegistryType) -> Option<Rewrite> {
    let data = rules.data();
    match of {
        RegistryType::Block if changes_ids(&data.blocks) => Some(Box::new(|id| rules.new_block(id))),
        RegistryType::Item if changes_ids(&data.items) => Some(Box::new(|id| rules.new_item(id))),
        RegistryType::Enchantment if changes_ids(&data.enchantments) => Some(Box::new(|id| data.enchantments.as_ref()?.ids.get(id))),
        RegistryType::Fluid if changes_ids(&data.fluids) => Some(Box::new(|id| data.fluids.as_ref()?.ids.get(id))),
        RegistryType::Entity => Some(Box::new(|id| Some(rules.new_entity(id)))),
        _ => None,
    }
}

fn new_tags(rules: Rules, of: RegistryType) -> Option<&'static TagTable> {
    let tags = &rules.data().tags;
    match of {
        RegistryType::Block => tags.blocks.as_ref(),
        RegistryType::Item => tags.items.as_ref(),
        RegistryType::Fluid => tags.fluids.as_ref(),
        RegistryType::Entity => tags.entities.as_ref(),
        _ => None,
    }
}

pub(crate) fn handle_generic(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    let size = *wrapper.passthrough(VAR_INT)?;
    let mut new_size = size;
    let mut seen = [false; RegistryType::ALL.len()];
    for _ in 0..size {
        let registry = wrapper.read(STRING)?;
        let stripped = strip_minecraft_namespace(&registry);
        if rules.removed_registries().contains(&stripped) {
            new_size -= 1;
            for _ in 0..wrapper.read(VAR_INT)? {
                wrapper.read(STRING)?;
                wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
            }
            continue;
        }
        let known = RegistryType::ALL.iter().zip(&mut seen).find(|it| it.0.1 == stripped);
        let of = known.map(|((of, _), seen)| {
            *seen = true;
            *of
        });
        wrapper.write(STRING, registry);
        handle(rules, wrapper, of)?;
    }
    for ((of, name), seen) in RegistryType::ALL.into_iter().zip(seen) {
        let Some(tags) = new_tags(rules, of).filter(|_| !seen) else { continue };
        wrapper.write(STRING, name.into());
        write(wrapper, tags.iter().map(|(name, ids)| (name.into(), ids.collect())).collect());
        new_size += 1;
    }
    if size != new_size {
        wrapper.set(VAR_INT, 0, new_size)?;
    }
    Ok(())
}

fn handle(rules: Rules, wrapper: &mut Wrapper<'_>, of: Option<RegistryType>) -> Result<(), Error> {
    if let Some(of) = of
        && rules.handle_tags(wrapper, of)?
    {
        return Ok(());
    }
    let rewrite = of.and_then(|it| rewrite(rules, it));
    let size = usize::try_from(wrapper.read(VAR_INT)?).map_err(|_| ErrorKind::Malformed("a number of tags"))?;
    let mut tags = Vec::new();
    for _ in 0..size {
        let name = wrapper.read(STRING)?;
        let mut ids = wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
        if let Some(rewrite) = &rewrite {
            ids = ids.into_iter().filter_map(rewrite).filter(|&it| it != -1).collect();
        }
        tags.push((name, ids));
    }
    if let Some(new) = of.and_then(|it| new_tags(rules, it)) {
        let known = tags.iter().map(|it| strip_minecraft_namespace(&it.0)).collect::<HashSet<_>>();
        let new = new.iter().filter(|it| !known.contains(strip_minecraft_namespace(it.0)));
        let new = new.map(|(name, ids)| (name.into(), ids.collect())).collect::<Vec<_>>();
        tags.extend(new);
    }
    write(wrapper, tags);
    Ok(())
}

fn write(wrapper: &mut Wrapper<'_>, tags: Vec<(String, Vec<i32>)>) {
    wrapper.write(VAR_INT, tags.len() as i32);
    for (name, ids) in tags {
        wrapper.write(STRING, name);
        wrapper.write(VAR_INT_ARRAY_PRIMITIVE, ids);
    }
}
