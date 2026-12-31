// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/TagRewriter.java

use super::{Rules, changes_ids};
use crate::data::TagTable;
use crate::key::strip_minecraft_namespace;
use crate::protocol::Registry;
use crate::types::{STRING, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};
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

/// A tag that the client expects: of what, its name, and the new ids
pub(crate) type Added = (RegistryType, &'static str, &'static [i32]);

/// What a step does with tags besides giving them new ids. No name has the namespace of Minecraft where it is looked for.
pub(crate) struct Changes {
    pub(crate) removed_registries: &'static [&'static str],
    pub(crate) renamed: &'static [(RegistryType, &'static str, &'static str)],
    pub(crate) removed: &'static [(RegistryType, &'static str)],
    /// Those before the ones of our tables and those after them
    pub(crate) added: [&'static [Added]; 2],
}

impl Changes {
    pub(crate) const NONE: Self = Self { removed_registries: &[], renamed: &[], removed: &[], added: [&[], &[]] };
}

pub(crate) type Rewrite = Box<dyn Fn(i32) -> Option<i32>>;

/// `getRewriter`
pub(crate) fn rewrite(rules: Rules, of: RegistryType) -> Option<Rewrite> {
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

/// `getNewTags`, `None` if there never were any
fn new_tags(rules: Rules, of: RegistryType) -> Option<impl Iterator<Item = (&'static str, Vec<i32>)>> {
    let table = table(rules, of);
    let [before, after] = rules.tags().added.map(|it| it.iter().filter(move |it| it.0 == of));
    let is_there = table.is_some() || before.clone().chain(after.clone()).next().is_some();
    let own = |it: &Added| (it.1, it.2.to_vec());
    is_there.then(|| {
        before.map(own).chain(table.into_iter().flat_map(TagTable::iter).map(|(name, ids)| (name, ids.collect()))).chain(after.map(own))
    })
}

fn table(rules: Rules, of: RegistryType) -> Option<&'static TagTable> {
    let tags = &rules.data().tags;
    match of {
        RegistryType::Block => tags.blocks.as_ref(),
        RegistryType::Item => tags.items.as_ref(),
        RegistryType::Fluid => tags.fluids.as_ref(),
        RegistryType::Entity => tags.entities.as_ref(),
        _ => None,
    }
}

/// `appendNewTags`
pub(crate) fn append_new(rules: Rules, wrapper: &mut Wrapper<'_>, of: RegistryType) {
    let new = new_tags(rules, of).into_iter().flatten().map(|(name, ids)| (name.into(), ids));
    write(wrapper, new.collect());
}

/// Without the names of the registries, in an order that everybody knows, until this one
pub(crate) fn register(registry: &mut Registry, rules: Rules, packet: PacketType, last: Option<RegistryType>) {
    registry.register(packet, move |wrapper, context| handle_until(rules, wrapper, context, last));
}

/// `getHandler`
pub(crate) fn handle_until(
    rules: Rules,
    wrapper: &mut Wrapper<'_>,
    context: &mut Context<'_>,
    last: Option<RegistryType>,
) -> Result<(), Error> {
    for (of, _) in RegistryType::ALL {
        rules.handle_tags(rules, wrapper, context, of)?;
        if Some(of) == last {
            break;
        }
    }
    Ok(())
}

pub(crate) fn register_generic(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| rules.handle_all_tags(rules, wrapper, context));
}

pub(crate) fn handle_generic(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let size = *wrapper.passthrough(VAR_INT)?;
    let mut new_size = size;
    let mut seen = [false; RegistryType::ALL.len()];
    for _ in 0..size {
        let registry = wrapper.read(STRING)?;
        let stripped = strip_minecraft_namespace(&registry);
        if rules.removed_registries().contains(&stripped) || rules.tags().removed_registries.contains(&stripped) {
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
        match of {
            Some(of) => rules.handle_tags(rules, wrapper, context, of)?,
            None => handle(rules, wrapper, None)?,
        }
    }
    for ((of, name), seen) in RegistryType::ALL.into_iter().zip(seen) {
        let Some(tags) = new_tags(rules, of).filter(|_| !seen) else { continue };
        wrapper.write(STRING, name.into());
        write(wrapper, tags.map(|(name, ids)| (name.into(), ids)).collect());
        new_size += 1;
    }
    if size != new_size {
        wrapper.set(VAR_INT, 0, new_size)?;
    }
    Ok(())
}

/// `handle` without what is particular about a step
pub(crate) fn handle(rules: Rules, wrapper: &mut Wrapper<'_>, of: Option<RegistryType>) -> Result<(), Error> {
    handle_with(rules, wrapper, of, &[])
}

/// The same, with more tags that nothing is in
pub(crate) fn handle_with(rules: Rules, wrapper: &mut Wrapper<'_>, of: Option<RegistryType>, empty: &[String]) -> Result<(), Error> {
    let Changes { renamed, removed, .. } = rules.tags();
    let rewrite = of.and_then(|it| rewrite(rules, it));
    let size = usize::try_from(wrapper.read(VAR_INT)?).map_err(|_| ErrorKind::Malformed("a number of tags"))?;
    let mut tags = Vec::new();
    for _ in 0..size {
        let mut name = wrapper.read(STRING)?;
        let new_name = renamed.iter().find(|it| Some(it.0) == of && it.1 == strip_minecraft_namespace(&name));
        if let Some((_, _, new)) = new_name {
            name = (*new).into();
        }
        let mut ids = wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
        if let Some(rewrite) = &rewrite {
            ids = ids.into_iter().filter_map(rewrite).filter(|&it| it != -1).collect();
        }
        tags.push((name, ids));
    }
    let new = of.and_then(|it| new_tags(rules, it));
    if new.is_some() || !empty.is_empty() {
        // One that is removed is still known
        let known = tags.iter().map(|it| strip_minecraft_namespace(&it.0)).collect::<HashSet<_>>();
        let new = new.into_iter().flatten().map(|(name, ids)| (name.to_owned(), ids));
        let new = new.chain(empty.iter().map(|it| (it.clone(), Vec::new())));
        let new = new.filter(|it| !known.contains(strip_minecraft_namespace(&it.0))).collect::<Vec<_>>();
        remove(&mut tags, removed, of);
        tags.extend(new);
    } else {
        remove(&mut tags, removed, of);
    }
    write(wrapper, tags);
    Ok(())
}

fn remove(tags: &mut Vec<(String, Vec<i32>)>, removed: &[(RegistryType, &str)], of: Option<RegistryType>) {
    if removed.iter().any(|it| Some(it.0) == of) {
        tags.retain(|tag| !removed.iter().any(|it| Some(it.0) == of && it.1 == strip_minecraft_namespace(&tag.0)));
    }
}

fn write(wrapper: &mut Wrapper<'_>, tags: Vec<(String, Vec<i32>)>) {
    wrapper.write(VAR_INT, tags.len() as i32);
    for (name, ids) in tags {
        wrapper.write(STRING, name);
        wrapper.write(VAR_INT_ARRAY_PRIMITIVE, ids);
    }
}
