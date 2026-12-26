//! What steps do with the parts of packets. The classes `rewriter` of ViaVersion and ViaBackwards.

pub(crate) mod attribute;
pub(crate) mod block;
pub(crate) mod command;
pub(crate) mod entity;
pub(crate) mod entity_data;
pub(crate) mod item;
pub(crate) mod item_packets;
pub(crate) mod nbt;
pub(crate) mod particle;
pub(crate) mod recipe;
pub(crate) mod registry;
pub(crate) mod sound;
pub(crate) mod statistics;
pub(crate) mod tag;
pub(crate) mod text;
pub(crate) mod text_packets;

use crate::chunk::Chunk;
use crate::data::{EntityType, EntityTypes, Mapped, StepData, TextMap};
use crate::entity_data::EntityData;
use crate::item::Item;
use crate::item::hashed::HashedItem;
use crate::item::rewrite::{Rewriting, Role};
use crate::nbt::{Compound, Tag};
use crate::particle::Particle;
use crate::types::RegistryEntry;
use crate::version_types::VersionTypes;
use crate::{Context, Error, Wrapper};

/// What is particular about a step, for the handlers that many steps share.
///
/// Java has a class with overridden methods for each kind of rewriter and step. Here a step has one of these.
pub(crate) trait Rewriters: Send + Sync {
    fn data(&self) -> &'static StepData;

    /// Whether the step belongs to ViaBackwards or ViaRewind
    fn is_backwards(&self) -> bool;

    /// The types that `typeFromId` of the step gives
    fn entity_types(&self) -> &'static EntityTypes;

    /// Handles the tags of a registry in another way. `false` if it is not another way.
    fn handle_tags(&self, _: &mut Wrapper<'_>, _: tag::RegistryType) -> Result<bool, Error> {
        Ok(false)
    }

    /// Registries that the client doesn't know, without their namespace
    fn removed_registries(&self) -> &'static [&'static str] {
        &[]
    }

    /// Entries that the client expects in registries and the server doesn't have
    fn added_entries(&self) -> &'static [(&'static str, NewEntries)] {
        &[]
    }

    /// Changes an entry of a registry, whose name has no namespace
    fn handle_registry_entry(&self, _registry: &str, _entry: &mut Tag) -> Result<(), Error> {
        Ok(())
    }

    /// Changes what is written in a dialog, after its texts
    fn handle_dialog_body(&self, _: &mut Compound) -> Result<(), Error> {
        Ok(())
    }

    /// Keys of texts that the client doesn't know, with the text itself
    fn translations(&self) -> Option<&'static TextMap> {
        None
    }

    /// Changes an item in a text, after what is the same for all steps. The id is the new one.
    fn handle_show_item(&self, _id: &str, _components: &mut Compound) {}

    /// How values are written before and after the step
    fn version_types(&self) -> Option<(&'static VersionTypes, &'static VersionTypes)> {
        None
    }

    /// What the names of backups in an item begin with, `nbtTagName`
    fn backup_name(&self) -> &'static str {
        ""
    }

    /// The version of the server, as it stands in the names of its items
    fn server_version(&self) -> &'static str {
        ""
    }

    /// Whether the client of the step sends only hashes of the items that it has, `addItemHasher`
    fn hashes_items(&self) -> bool {
        false
    }

    /// Keeps what the client doesn't know, `backupInconvertibleData`
    fn back_up_item(&self, _: &Item, _backup: &mut Compound) -> Result<(), Error> {
        Ok(())
    }

    /// And gives it back to the server, `restoreBackupData`
    fn restore_item(&self, _: Rules, _: &mut Item, _custom: &mut Compound) -> Result<(), Error> {
        Ok(())
    }

    /// `handleItemDataComponentsToClient`
    fn item_to_client(&self, rules: Rules, item: &mut Item) -> Result<(), Error> {
        item::data_to_client(rules, item)
    }

    /// `handleItemDataComponentsToServer`
    fn item_to_server(&self, rules: Rules, item: &mut Item) -> Result<(), Error> {
        item::data_to_server(rules, item)
    }

    /// Changes the hashes of an item that the client has, before their ids
    fn handle_hashed_item(&self, _: &mut HashedItem) {}

    /// `ParticleRewriter.rewriteParticle`
    fn rewrite_particle(&self, rules: Rules, context: &mut Context<'_>, particle: &mut Particle) -> Result<(), Error> {
        particle::rewrite(rules, context, particle)
    }

    /// Changes one of the data of an entity, `EntityDataFilter`. `false` if the client must not get it.
    fn handle_entity_data(
        &self,
        rules: Rules,
        context: &mut Context<'_>,
        _: Option<EntityType>,
        data: &mut EntityData,
    ) -> Result<bool, Error> {
        entity_data::change(rules, context, data)?;
        Ok(true)
    }

    /// Changes a chunk after its blocks have their new ids
    fn handle_chunk(&self, _: &mut Context<'_>, _: &mut Chunk) -> Result<(), Error> {
        Ok(())
    }

    /// The type is the new one. What is usual is only so since 1.21.5.
    fn handle_block_entity(&self, _: Rules, _: &mut Context<'_>, _of_type: i32, _: &mut Compound) -> Result<(), Error> {
        Ok(())
    }
}

/// Makes entries of a registry
pub(crate) type NewEntries = fn() -> Vec<RegistryEntry>;

pub(crate) type Rules = &'static dyn Rewriters;

/// `!Mappings.isIntIdIdentity`
pub(crate) fn changes_ids(registry: &Option<Mapped>) -> bool {
    registry.as_ref().is_some_and(|it| !it.ids.is_identity())
}

/// `!Mappings.isFullIdentity`
pub(crate) fn changes(registry: &Option<Mapped>) -> bool {
    registry.as_ref().is_some_and(|it| !it.is_full_identity())
}

/// With the namespace that our tables leave out
pub(crate) fn full_name(name: &str) -> String {
    if name.contains(':') { name.into() } else { format!("minecraft:{name}") }
}

impl dyn Rewriters {
    fn to_client(&'static self, role: Role, id: i32) -> Option<i32> {
        Rewriting { rules: self, to_client: true }.id(role, id)
    }

    pub(crate) fn new_block_state(&self, id: i32) -> i32 {
        self.data().block_states.as_ref().and_then(|it| it.ids.get(id)).unwrap_or(0)
    }

    pub(crate) fn new_block(&'static self, id: i32) -> Option<i32> {
        self.to_client(Role::Block, id)
    }

    pub(crate) fn new_item(&'static self, id: i32) -> Option<i32> {
        self.to_client(Role::Item, id)
    }

    pub(crate) fn new_entity(&self, id: i32) -> i32 {
        self.data().entities.as_ref().and_then(|it| it.ids.get(id)).unwrap_or(id)
    }

    /// The type of what the server calls so
    pub(crate) fn entity_type(&self, id: i32) -> Option<EntityType> {
        self.entity_types().by_id(if self.is_backwards() { id } else { self.new_entity(id) })
    }

    /// `typeFromId(String)`
    fn entity_type_named(&self, name: &str) -> Option<EntityType> {
        let entities = self.data().entities.as_ref()?;
        let id = if self.is_backwards() { entities.id(name) } else { entities.mapped_id(name) };
        self.entity_types().by_id(id?)
    }
}
