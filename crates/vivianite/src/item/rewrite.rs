//! Which ids the values of components have after a step

use crate::data::{Mapped, StepData};
use crate::rewriter::Rules;

/// What an id stands for
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Item,
    Block,
    Entity,
    BlockEntity,
    Sound,
    MobEffect,
    Potion,
    Attribute,
    DataComponent,
}

/// What stands for a sound that is gone
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Missing {
    /// The sound `viaversion:unknown`
    Unknown,
    /// No sound at all
    Nothing,
}

/// A [super::shape::Shape::Holder] of a sound with its name and the range 0
pub(super) const UNKNOWN_SOUND: &[u8] = b"\x00\x12viaversion:unknown\x01\x00\x00\x00\x00";

/// A step and the direction of the packet
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/Rewritable.java
#[derive(Clone, Copy)]
pub(crate) struct Rewriting {
    pub(crate) rules: Rules,
    pub(crate) to_client: bool,
}

impl Rewriting {
    pub(crate) fn data(&self) -> &'static StepData {
        self.rules.data()
    }

    /// The new id. A registry without mappings changes nothing.
    pub(crate) fn id(&self, role: Role, id: i32) -> Option<i32> {
        let data = self.data();
        let registry = match role {
            Role::Item => &data.items,
            Role::Block => &data.blocks,
            Role::Entity => &data.entities,
            Role::BlockEntity => &data.block_entities,
            Role::Sound => &data.sounds,
            Role::MobEffect => &data.mob_effects,
            Role::Potion => &data.potions,
            Role::Attribute => &data.attributes,
            Role::DataComponent => &data.data_components,
        };
        let Some(registry) = registry else { return Some(id) };
        if role == Role::BlockEntity {
            // Java uses the ids to the client in both directions
            return Some(registry.ids.get(id).unwrap_or(0));
        }
        let new = if self.to_client { registry.ids.get(id) } else { registry.back.as_ref().and_then(|it| it.get(id)) };
        if self.rules.keeps_missing_ids() {
            return new;
        }
        // ViaBackwards and ViaRewind have other ids for what is missing
        new.or(match (role, self.to_client, self.rules.is_backwards()) {
            (Role::Item, true, false) | (Role::Item, false, true) | (Role::Block, true, false) => Some(0),
            (Role::Item, false, false) | (Role::Block, false, _) => Some(1),
            _ => None,
        })
    }

    /// `rewriteItem(String)`: `None` if nobody knows this name, `Some(None)` if the item is gone
    pub(crate) fn item_name(&self, name: &str) -> Option<Option<&'static str>> {
        let items: &Mapped = self.data().items.as_ref()?;
        if self.to_client { items.id(name).map(|_| items.new_name(name)) } else { items.mapped_id(name).map(|_| items.old_name(name)) }
    }
}
