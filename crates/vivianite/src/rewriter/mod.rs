//! What steps do with the parts of packets. The classes `rewriter` of ViaVersion and ViaBackwards.

pub(crate) mod attribute;
pub(crate) mod block;
pub(crate) mod block_storage;
pub(crate) mod chat;
pub(crate) mod colors;
pub(crate) mod command;
pub(crate) mod enchantments;
pub(crate) mod entity;
pub(crate) mod entity_data;
pub(crate) mod item;
pub(crate) mod item_packets;
pub(crate) mod legacy_enchantments;
pub(crate) mod legacy_items;
pub(crate) mod legacy_sounds;
pub(crate) mod legacy_texts;
pub(crate) mod map;
pub(crate) mod nbt;
pub(crate) mod old_enchantments;
pub(crate) mod particle;
pub(crate) mod position;
pub(crate) mod recipe;
pub(crate) mod recipes;
pub(crate) mod registry;
pub(crate) mod sound;
pub(crate) mod statistics;
pub(crate) mod tag;
pub(crate) mod tagged_item;
pub(crate) mod text;
pub(crate) mod text_packets;

use crate::chunk::{BlockEntity, Chunk};
use crate::data::{EMPTY, EntityType, EntityTypes, LegacyItems, Mapped, ObjectType, StepData, TextMap};
use crate::entity_data::EntityData;
use crate::item::Item;
use crate::item::hashed::HashedItem;
use crate::item::rewrite::{Rewriting, Role};
use crate::java::Event;
use crate::json::Object;
use crate::nbt::{Compound, Tag, Text};
use crate::particle::Particle;
use crate::types::RegistryEntry;
use crate::version_types::VersionTypes;
use crate::{Context, Error, Wrapper};

/// What is particular about a step, for the handlers that many steps share.
///
/// Java has a class with overridden methods for each kind of rewriter and step. Here a step has one of these.
pub(crate) trait Rewriters: Send + Sync {
    fn data(&self) -> &'static StepData {
        &EMPTY
    }

    /// Whether the step belongs to ViaBackwards or ViaRewind
    fn is_backwards(&self) -> bool;
    /// Whether the rewriter of items is one of ViaBackwards, which writes into an item what it was
    fn backs_up_items(&self) -> bool {
        self.is_backwards()
    }

    /// `getRegistryDataRewriter() != null`
    fn has_registries(&self) -> bool {
        true
    }

    /// `getComponentRewriter() != null`: whether the step has a rewriter of texts
    fn has_texts(&self) -> bool {
        true
    }

    /// Whether the packets have the texts as JSON, as before 1.20.3
    fn has_json_texts(&self) -> bool {
        false
    }

    /// How the texts are written, `None` since 1.21.5
    fn old_texts(&self) -> Option<text::OldTexts> {
        None
    }

    /// The types that `typeFromId` of the step gives
    fn entity_types(&self) -> &'static EntityTypes {
        const { &EntityTypes::NONE }
    }

    /// What stands for entities that the client doesn't know, `mapEntityTypeWithData`. Their ids are in the tables already.
    fn entity_replacements(&self) -> &'static [entity_data::Replacement] {
        &[]
    }

    /// The types of the data that are the name of an entity and whether it can be seen
    fn entity_name_types(&self) -> (i32, i32) {
        (0, 0)
    }

    /// `handleGeneric`: all tags of a packet
    fn handle_all_tags(&self, rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
        tag::handle_generic(rules, wrapper, context)
    }

    /// Handles the tags of a registry
    fn handle_tags(&self, rules: Rules, wrapper: &mut Wrapper<'_>, _: &mut Context<'_>, of: tag::RegistryType) -> Result<(), Error> {
        tag::handle(rules, wrapper, Some(of))
    }

    /// `handleSlotDisplay` of a step that has its own, after the kind was read. Says if it did anything
    fn slot_display(&self, _: &mut Wrapper<'_>, _: &str) -> Result<bool, Error> {
        Ok(false)
    }

    /// What it does with tags besides
    fn tags(&self) -> &'static tag::Changes {
        const { &tag::Changes::NONE }
    }

    /// Registries that the client doesn't know, without their namespace
    fn removed_registries(&self) -> &'static [&'static str] {
        &[]
    }

    /// Entries that the client expects in registries and the server doesn't have
    fn added_entries(&self) -> &'static [(&'static str, &'static [NewEntries])] {
        &[]
    }

    /// Changes an entry of a registry, whose name has no namespace
    fn handle_registry_entry(&self, _registry: &str, _key: &str, _entry: &mut Tag) -> Result<(), Error> {
        Ok(())
    }

    /// `RegistryDataRewriter.handle`, all of it
    fn handle_registry(
        &self,
        rules: Rules,
        context: &mut Context<'_>,
        name: &str,
        entries: Vec<RegistryEntry>,
    ) -> Result<Vec<RegistryEntry>, Error> {
        registry::handle(rules, context, name, entries)
    }

    /// `trackDimensionAndBiomes`
    fn track_dimensions(&self, context: &mut Context<'_>, name: &str, entries: &[RegistryEntry]) -> Result<(), Error> {
        registry::track_dimensions(context, name, entries)
    }

    /// `updateEnchantments`
    fn enchantments(&self, rules: Rules, context: &mut Context<'_>, entries: &mut Vec<RegistryEntry>) -> Result<(), Error> {
        registry::handle_enchantments(rules, context, entries)
    }

    /// `updateEnchantmentTerm`
    fn enchantment_term(&self, rules: Rules, term: &mut Compound) -> Result<(), Error> {
        registry::handle_term(rules, term)
    }

    /// Effects of enchantments that the client doesn't know, `removeEnchantmentEffects`
    fn removed_enchantment_effects(&self) -> &'static [&'static str] {
        &[]
    }

    /// Changes an effect of an enchantment, `addEnchantmentEffectRewriter`: whether there is something for this kind
    fn enchantment_effect(&self, _kind: &str, _effect: &mut Compound) -> Result<bool, Error> {
        Ok(false)
    }

    /// `updateBlockStateProvider`: whether it is another one now
    fn block_state_provider(&self, rules: Rules, provider: Option<&mut Compound>) -> Result<bool, Error> {
        registry::handle_block_state_provider(rules, provider.ok_or(nbt::MISSING)?)
    }

    /// `updateBlockState` of the registries
    fn block_state(&self, rules: Rules, state: &mut Tag) -> Result<bool, Error> {
        Ok(registry::handle_block_state(rules, state))
    }

    /// `RegistryDataRewriter.updateType`
    fn registry_type(&self, tag: &mut Compound, key: &str, registry: Option<&'static Mapped>) -> Result<(), Error> {
        registry::update_type(tag, key, registry);
        Ok(())
    }

    /// `handleParticleData` of the registries
    fn registry_particle(&self, rules: Rules, particle: &mut Compound) -> Result<(), Error> {
        registry::handle_particle(rules, particle)
    }

    /// Changes what is written in a dialog, after its texts
    fn handle_dialog_body(&self, _: &mut Context<'_>, _: &mut Compound) -> Result<(), Error> {
        Ok(())
    }

    /// Keys of texts that the client doesn't know, with the text itself
    fn translations(&self) -> Option<&'static TextMap> {
        None
    }

    /// `MappingData.getNewBlockStateId`
    fn new_state(&self, id: i32) -> i32 {
        self.data().block_states.as_ref().and_then(|it| it.ids.get(id)).unwrap_or(0)
    }

    /// Whether nothing stands for an id that the client doesn't know, a `checkValidity` of its own
    fn keeps_missing_ids(&self) -> bool {
        false
    }

    /// `mappedTranslationKey`: the text of a key that the client doesn't know
    fn mapped_translation(&self, key: &str) -> Result<Option<String>, Error> {
        Ok(self.translations().and_then(|it| it.get(key)).map(String::from))
    }

    /// `processCompoundTag`: changes a text that is a tag
    fn handle_text(&self, rules: Rules, context: &mut Context<'_>, text: &mut Compound) -> Result<(), Error> {
        text::process_compound(rules, context, text)
    }

    /// `handleTranslate`: gives a text of the client another key
    fn handle_translate(&self, rules: Rules, _: &mut Context<'_>, key: &mut Text) -> Result<(), Error> {
        text::handle_translate(rules, key)
    }

    /// The same for a text that is JSON
    fn handle_translate_json(&self, rules: Rules, object: &mut Object, key: &str) -> Result<(), Error> {
        text::handle_translate_json(rules, object, key)
    }

    /// `handleClickEvent`
    fn handle_click_event(&self, rules: Rules, context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
        text::handle_click_event(rules, context, event)
    }

    /// `handleHoverEvent`
    fn handle_hover_event(&self, rules: Rules, context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
        text::handle_hover_event(rules, context, event)
    }

    /// `handleWrittenBookContents`: the texts of a book among the components of an item in a text
    fn handle_book(&self, rules: Rules, context: &mut Context<'_>, components: &mut Compound) -> Result<(), Error> {
        text::handle_book(rules, context, components)
    }

    /// `handleShowItem`: changes an item in a text. Its components aren't in it meanwhile.
    fn handle_show_item(
        &self,
        rules: Rules,
        context: &mut Context<'_>,
        item: &mut Compound,
        components: Option<&mut Compound>,
    ) -> Result<(), Error> {
        text::show_item(rules, context, item, components)
    }

    /// `handleTag` of the rewriter of recipes: the tag that a slot shows
    fn recipe_tag(&self, rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
        recipe::tag(rules, wrapper)
    }

    /// How values are written before and after the step
    fn version_types(&self) -> Option<(&'static VersionTypes, &'static VersionTypes)> {
        None
    }

    /// How recipes are shown
    fn recipes(&self) -> recipe::Format {
        recipe::Format::V1_21_2
    }

    /// What the names of backups in an item begin with, `nbtTagName`
    fn backup_name(&self) -> &'static str {
        ""
    }

    /// The enchantments of tags that the client doesn't know
    fn old_enchantments(&self) -> old_enchantments::Unknown {
        old_enchantments::Unknown::default()
    }

    /// The same for those with numbers, up to 1.12.2
    fn legacy_enchantments(&self) -> legacy_enchantments::Unknown {
        legacy_enchantments::Unknown::default()
    }

    /// What stands for blocks and items that a client before 1.12.2 doesn't know
    fn legacy_items(&self) -> Option<&'static LegacyItems> {
        None
    }

    /// The block whose data in a chunk a step changes, `setBlockEntityHandler`
    fn legacy_block_entity(&self) -> Option<(i32, legacy_items::BlockEntityHandler)> {
        None
    }

    /// Sounds that a client before 1.12 doesn't know, `soundRewrites`
    fn legacy_sounds(&self) -> &'static [legacy_sounds::Sound] {
        &[]
    }

    /// `mapObjectType`: what is shown for an object that the client doesn't know
    fn object_replacements(&self) -> &'static [(ObjectType, legacy_items::Object)] {
        &[]
    }

    /// The version of the server, as it stands in the names of its items
    fn server_version(&self) -> &'static str {
        ""
    }

    /// `newEntityId`
    fn new_entity_id(&self, id: i32) -> i32 {
        self.data().entities.as_ref().and_then(|it| it.ids.get(id)).unwrap_or(id)
    }

    /// Whether the client of the step sends only hashes of the items that it has, `addItemHasher`
    fn hashes_items(&self) -> bool {
        false
    }

    /// Keeps what the client doesn't know, `backupInconvertibleData`
    fn back_up_item(&self, rules: Rules, context: &mut Context<'_>, item: &mut Item, _backup: &mut Compound) -> Result<(), Error> {
        if rules.is_backwards() { item::back_up_mapped(rules, context, item) } else { Ok(()) }
    }

    /// What a step does with each part of a text after what all do with it, `processText`
    fn own_json(&self, _: &mut Object) -> Result<(), Error> {
        Ok(())
    }

    /// What a step makes of what a text shows, before what all do with it
    fn before_json_hover_event(&self, _: &mut Object) -> Result<(), Error> {
        Ok(())
    }

    /// What a step does with what a text shows, after what all do with it, `handleHoverEvent`
    fn own_json_hover_event(&self, _: &mut Context<'_>, _: &mut Object) -> Result<(), Error> {
        Ok(())
    }

    /// Where a step doesn't do what all do with an item, `handleItemToClient`
    fn own_item_to_client(&self) -> Option<item::ItemToClient> {
        None
    }

    /// The same for `handleItemToServer`
    fn own_item_to_server(&self) -> Option<item::ItemToServer> {
        None
    }

    /// Whether the hashes of items are for a step that is nearer to the server, `BackwardsFullStructuredItemRewriter`
    fn keeps_hashes(&self) -> bool {
        false
    }

    /// Whether the ids within the components of an item change, `handleRewritablesToClient` and `handleRewritablesToServer`
    fn rewrites_components(&self) -> bool {
        true
    }

    /// And gives it back to the server, `restoreBackupData`
    fn restore_item(&self, _: &mut Item, _custom: &mut Compound) -> Result<(), Error> {
        Ok(())
    }

    /// `handleItemDataComponentsToClient`
    fn item_to_client(&self, rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
        item::data_to_client(rules, context, item)
    }

    /// `handleItemDataComponentsToServer`
    fn item_to_server(&self, rules: Rules, _: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
        item::data_to_server(rules, item)
    }

    /// Whether the hashes of each item are kept, as the client says less about it than its server wants to know
    fn stores_all_hashes(&self) -> bool {
        false
    }

    /// Whether the step takes the hashes back in any case, not only if it is the nearest one to the client that knows them
    fn is_first_serverbound(&self) -> bool {
        false
    }

    /// Changes the hashes of an item that the client has, before their ids
    fn handle_hashed_item(&self, _: &mut Context<'_>, _: &mut HashedItem) -> Result<(), Error> {
        Ok(())
    }

    /// `ParticleRewriter.rewriteParticle`
    fn rewrite_particle(&self, rules: Rules, context: &mut Context<'_>, particle: &mut Particle) -> Result<(), Error> {
        particle::rewrite(rules, context, particle)
    }

    /// Changes one of the data of an entity, all `EntityDataFilter` one after the other
    /// Changes all data of an entity in a packet
    fn handle_entity(&self, rules: Rules, context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>) -> Result<(), Error> {
        entity_data::handle(rules, context, entity, all)
    }

    fn before_remove(&self) -> Option<entity::BeforeRemove> {
        None
    }

    /// What a step does before it knows which entity the player is, `EntityTracker.setClientEntityId`
    fn before_client_entity(&self) -> Option<entity::BeforeRemove> {
        None
    }

    /// What it does before that
    fn before_clear(&self) -> Option<entity::AfterClear> {
        None
    }

    fn after_clear(&self) -> Option<entity::AfterClear> {
        None
    }

    /// What a step does when the player leaves all worlds, and not when it goes to another one: an own `EntityTracker.clear` alone
    fn after_reset(&self) -> Option<entity::AfterClear> {
        None
    }

    fn handle_entity_data(&self, _: &mut Event<'_, '_>) -> Result<(), Error> {
        Ok(())
    }

    /// Changes a chunk after its blocks have their new ids
    fn handle_chunk(&self, _: &mut Context<'_>, _: &mut Chunk) -> Result<(), Error> {
        Ok(())
    }

    /// The type is the new one. What is usual is only so since 1.21.5.
    fn handle_block_entity(&self, _: &mut Context<'_>, _: &mut BlockEntity) -> Result<(), Error> {
        Ok(())
    }
}

/// Makes entries of a registry
pub(crate) type NewEntries = fn() -> Result<Vec<RegistryEntry>, Error>;

pub(crate) type Rules = &'static dyn Rewriters;

/// `!Mappings.isIntIdIdentity`
pub(crate) fn changes_ids(registry: &Option<Mapped>) -> bool {
    registry.as_ref().is_some_and(|it| !it.ids.is_identity())
}

/// `Mappings.isIntIdIdentity`
pub(crate) fn keeps_ids(registry: Option<&Mapped>) -> bool {
    registry.is_none_or(|it| it.ids.is_identity())
}

/// `Mappings.isFullIdentity`
pub(crate) fn keeps_everything(registry: Option<&Mapped>) -> bool {
    registry.is_none_or(Mapped::is_full_identity)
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
        self.new_state(id)
    }

    pub(crate) fn new_block(&'static self, id: i32) -> Option<i32> {
        self.to_client(Role::Block, id)
    }

    pub(crate) fn new_item(&'static self, id: i32) -> Option<i32> {
        self.to_client(Role::Item, id)
    }

    pub(crate) fn new_entity(&self, id: i32) -> i32 {
        self.new_entity_id(id)
    }

    /// The type of what the server calls so
    pub(crate) fn entity_type(&self, id: i32) -> Option<EntityType> {
        self.entity_types().by_id(if self.is_backwards() { id } else { self.new_entity(id) })
    }

    /// `typeFromId(String)`
    pub(crate) fn entity_type_named(&self, name: &str) -> Option<EntityType> {
        let entities = self.data().entities.as_ref()?;
        let id = if self.is_backwards() { entities.id(name) } else { entities.mapped_id(name) };
        self.entity_types().by_id(id?)
    }
}
