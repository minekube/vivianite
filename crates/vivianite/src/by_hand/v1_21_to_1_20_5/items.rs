use super::storage::EnchantmentsPaintingsStorage;
use crate::generated::api::enchantments::{EnchantmentsType1_20_5, TYPE1_20_5};
use crate::generated::v1_21_to_1_20_5::RULES;
use crate::generated::v1_21_to_1_20_5::open_screen_storage::OpenScreenStorage;
use crate::item::components::{ENCHANTMENTS1_20_5, STORED_ENCHANTMENTS1_20_5};
use crate::item::{Component, Item};
use crate::nbt::{Compound, Tag};
use crate::rewriter::{enchantments, item};
use crate::text::{Color, Component as TextComponent, Content, SerializerVersion};
use crate::types::{Named, SHORT, UNSIGNED_BYTE};
use crate::{Context, Error, Wrapper};

const GRAY: Color = Color::Named(7);
/// The menu with a table for enchantments
const ENCHANTMENT: i32 = 13;

// Needs: Enchantments1_20_5.ENCHANTMENTS
fn known() -> &'static crate::key::KeyMappings {
    &crate::generated::v1_20_3_to_1_20_5::enchantments1_20_5::ENCHANTMENTS
}

// Instead of: BlockItemPacketRewriter1_21.registerPackets/0 CONTAINER_SET_DATA #31f2fe55
pub(crate) fn container_set_data(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(UNSIGNED_BYTE)?; // Container
    let is_hint = (4..=6).contains(wrapper.passthrough(SHORT)?);
    if is_hint && context.storage::<OpenScreenStorage>()?.menu_type == ENCHANTMENT {
        let id = wrapper.passthrough(SHORT)?;
        let name = context.storage::<EnchantmentsPaintingsStorage>()?.enchantment_name(i32::from(*id))?;
        *id = name.and_then(|it| known().key_to_id(it)).unwrap_or(-1) as i16;
    }
    Ok(())
}

/// The line that stands for an enchantment in the text of an item
fn describe(storage: &EnchantmentsPaintingsStorage, id: i32, level: i32) -> Result<Option<Tag>, Error> {
    let Some(description) = storage.enchantment_description(id)? else { return Ok(Some(Tag::String("Unknown enchantment".into()))) };
    let mut text = SerializerVersion::V1_20_5.read_tag(description)?;
    text.style.italic = Some(false);
    text.style.color = Some(GRAY);
    if level != 1 || storage.enchantment_max_level(id)? != 1 {
        text.siblings.push(TextComponent::from(Content::Text(" ".into())));
        text.siblings.push(Content::translation(format!("enchantment.level.{level}").as_str().into(), Vec::new()).into());
    }
    SerializerVersion::V1_20_5.to_tag(&text).map(Some)
}

// Instead of: BlockItemPacketRewriter1_21.backupInconvertibleData/4 #88f815af
// Needs: BlockItemPacketRewriter1_21.backupInconvertibleData/1
pub(crate) fn back_up(context: &mut Context<'_>, item: &mut Item, _: &Compound) -> Result<(), Error> {
    item.components.set_lookup(item::lookup(RULES, true));
    for (key, is_stored) in [(&ENCHANTMENTS1_20_5, false), (&STORED_ENCHANTMENTS1_20_5, true)] {
        if !item.components.has(key) {
            continue;
        }
        let storage = &*context.storage::<EnchantmentsPaintingsStorage>()?;
        let new_id = |id| {
            let name = storage.enchantment_name(id)?;
            Ok(name.and_then(|it| known().key_to_id(it)).unwrap_or(-1))
        };
        enchantments::to_client(RULES, &mut item.components, key, is_stored, new_id, |id, level| describe(storage, id, level))?;
    }
    crate::generated::v1_21_to_1_20_5::block_item_packet_rewriter1_21::backup_inconvertible_data_2(item)?;
    item::back_up_mapped(RULES, context, item)
}

// Instead of: BlockItemPacketRewriter1_21.rewriteEnchantmentToServer/3 #e68a588a
pub(crate) fn enchantments_to_server(
    context: &mut Context<'_>,
    item: &mut Item,
    (key, _): (&'static Component, &'static Named<EnchantmentsType1_20_5>),
) -> Result<(), Error> {
    let Some(mut all) = item.components.value(key, TYPE1_20_5)? else { return Ok(()) };
    let storage = context.storage::<EnchantmentsPaintingsStorage>()?;
    let mut updated = Vec::new();
    for (&id, &level) in all.enchantments.entries()? {
        let Some(name) = known().id_to_key(id) else { continue };
        let new = storage.enchantment_id(name)?;
        if id != new {
            updated.push((id, new, level));
        }
    }
    for (id, ..) in &updated {
        all.enchantments.remove(id);
    }
    for (_, new, level) in updated {
        all.enchantments.put(new, level)?;
    }
    item.components.change_value(key, TYPE1_20_5, &all)
}

// Instead of: ComponentRewriter1_21.removeUnknownEnchantments/1 #8e6a9a22
pub(crate) fn remove_unknown_enchantments(enchantments: Option<&mut Compound>) -> Result<(), Error> {
    crate::rewriter::text::retain_enchantments(enchantments, |name, _| known().key_to_id(&name.to_utf8()).is_some());
    Ok(())
}
