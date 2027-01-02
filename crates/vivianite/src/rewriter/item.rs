//! Items with components: new ids, and in their custom data what the server has to get back
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/StructuredItemRewriter.java
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/BackwardsStructuredItemRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/BackwardsFullStructuredItemRewriter.java

use super::{Rules, full_name, legacy_items, tagged_item};
use crate::item::components::{CUSTOM_DATA, CUSTOM_MODEL_DATA1_20_5, CUSTOM_MODEL_DATA1_21_4, CUSTOM_NAME, ITEM_NAME, LORE, move_value};
use crate::item::hash::{self, Hashing};
use crate::item::hashed::HashedItem;
use crate::item::rewrite::{Rewriting, Role};
use crate::item::shape::{Copying, Nbt, fields};
use crate::item::{Component, Components, Content, Data, Entries, Item, Lookup};
use crate::nbt::{Compound, Tag};
use crate::types::{Text, Type, VarInt};
use crate::version_types::VersionTypes;
use crate::{Context, Error, ErrorKind, Input, ProtocolVersion};
use std::cell::RefCell;

/// Whether the custom data are ours alone
pub(crate) const MARKER: &str = "VV|custom_data";
const ORIGINAL_HASHES: &str = "VV|original_hashes";
/// Whether a step has already told the resource pack which item it was
const MODEL_DATA_MARKER: &str = "VB|injected_cmd";

/// Without its types a step can't have items
const NO_ITEMS: ErrorKind = ErrorKind::Malformed("an item without a version");

pub(crate) fn types(rules: Rules) -> Result<(&'static VersionTypes, &'static VersionTypes), Error> {
    rules.version_types().ok_or_else(|| NO_ITEMS.into())
}

/// Whether items have a tag on both sides of the step
fn has_tags(rules: Rules) -> Result<bool, Error> {
    let (before, after) = types(rules)?;
    Ok(before.item.0.tag().is_some() && after.item.0.tag().is_some())
}

pub(crate) fn lookup(rules: Rules, is_after: bool) -> Lookup {
    Lookup { components: rules.data().data_components.as_ref(), is_after }
}

/// `nbtTagName(String)`
pub(crate) fn backup_name(rules: Rules, name: &str) -> String {
    format!("{}|{name}", rules.backup_name())
}

/// `createCustomTag`
fn custom_tag(item: &mut Item, ids: Lookup) -> Result<&mut Compound, Error> {
    if item.components.compound(&CUSTOM_DATA)?.is_none() {
        let mut tag = Compound::new();
        tag.put(MARKER, Tag::Byte(1));
        item.components.set(&CUSTOM_DATA, Data::Compound(tag), ids);
    }
    item.components.compound(&CUSTOM_DATA)?.ok_or_else(|| NO_ITEMS.into())
}

/// `saveTag`: only the first value counts
pub(crate) fn save(rules: Rules, item: &mut Item, name: &str, value: Tag) -> Result<(), Error> {
    let custom = custom_tag(item, lookup(rules, true))?;
    let name = backup_name(rules, name);
    if !custom.contains(&name) {
        custom.put(name, value);
    }
    Ok(())
}

/// `removeBackupTag`
pub(crate) fn take(rules: Rules, custom: &mut Compound, name: &str) -> Option<Tag> {
    custom.remove(&backup_name(rules, name))
}

pub(crate) fn read_tag(bytes: &[u8]) -> Result<Option<Tag>, Error> {
    Nbt::Any.read(&mut Input::new(bytes, Input::CLIENTBOUND_DEPTH))
}

pub(crate) fn tag_data(tag: &Tag) -> Result<Data, Error> {
    let mut bytes = Vec::new();
    tag.write(&mut bytes)?;
    Ok(Data::Bytes(bytes))
}

pub(crate) fn number_data(number: i32) -> Data {
    let mut bytes = Vec::new();
    VarInt::put(&mut bytes, number);
    Data::Bytes(bytes)
}

pub(crate) fn number(item: &Item, kind: &'static Component) -> Result<Option<i32>, Error> {
    item.components.bytes(kind).map(|it| VarInt::get(&mut Input::new(it, 0))).transpose()
}

/// What a step does with an item for the client, with whether it is tracked
pub(crate) type ItemToClient = fn(&mut Context<'_>, &mut Item, bool) -> Result<(), Error>;
pub(crate) type ItemToServer = fn(&mut Context<'_>, &mut Item) -> Result<(), Error>;

/// `removeServerBackupData`: somebody could have made up what we want to get back
pub(crate) fn remove_foreign_backup(rules: Rules, item: &mut Item) -> Result<(), Error> {
    if let Some(custom) = item.components.compound(&CUSTOM_DATA)? {
        let own = backup_name(rules, "");
        custom.retain(|name, _| !name.as_bytes().starts_with(own.as_bytes()));
    }
    Ok(())
}

/// `handleItemToClient`. An item in a container that the client can click on is tracked: it answers with hashes of what it got,
/// and the server compares them with those of what it has sent.
pub(crate) fn to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item, is_tracked: bool) -> Result<(), Error> {
    match rules.own_item_to_client() {
        Some(own) => own(context, item, is_tracked),
        None => base_to_client(rules, context, item, is_tracked),
    }
}

/// What all steps do, which one can do more around
pub(crate) fn base_to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item, is_tracked: bool) -> Result<(), Error> {
    if rules.legacy_items().is_some() {
        return legacy_items::to_client(rules, context, item);
    }
    if has_tags(rules)? {
        return tagged_item::to_client(rules, context, item);
    }
    if item.is_empty() {
        return Ok(());
    }
    remove_foreign_backup(rules, item)?;
    let original = if is_tracked && rules.hashes_items() { hash_if_needed(rules, context, item)? } else { None };
    update_ids(rules, item, true);

    let mut backup = Compound::new();
    rules.back_up_item(rules, context, item, &mut backup)?;
    if !backup.is_empty() {
        save(rules, item, "backup", Tag::Compound(backup))?;
    }

    if rules.data().items.is_some() {
        item.set_id(rules.new_item(item.id).unwrap_or(-1))?;
    }
    rewrite(rules, context, item, true)?;
    rules.item_to_client(rules, context, item)?;
    item.components.remove_unmapped();
    match original {
        Some(original) => store_original(rules, context, item, original),
        None => Ok(()),
    }
}

/// `handleItemToServer`
pub(crate) fn to_server(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    match rules.own_item_to_server() {
        Some(own) => own(context, item),
        None => base_to_server(rules, context, item),
    }
}

/// What all steps do, which one can do more around
pub(crate) fn base_to_server(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if rules.legacy_items().is_some() {
        return legacy_items::to_server(rules, context, item);
    }
    if has_tags(rules)? {
        return tagged_item::to_server(rules, context, item);
    }
    if item.is_empty() {
        return Ok(());
    }
    if rules.keeps_hashes() && context.route().server() >= ProtocolVersion::V1_21_5 && !context.world().insta_build {
        only_hashes(item)?;
    }
    if rules.data().items.is_some() {
        item.set_id(Rewriting { rules, to_client: false }.id(Role::Item, item.id).unwrap_or(-1))?;
    }
    update_ids(rules, item, false);
    rewrite(rules, context, item, false)?;
    if let Some(custom) = item.components.compound(&CUSTOM_DATA)?.map(std::mem::take) {
        restore(rules, item, custom)?;
    }
    rules.item_to_server(rules, context, item)?;
    item.components.remove_unmapped();
    Ok(())
}

/// The server needs nothing but the amount, the id and the hashes of an item that a player can't make up
fn only_hashes(item: &mut Item) -> Result<(), Error> {
    let Some(custom) = item.components.compound(&CUSTOM_DATA)? else {
        item.components.clear();
        return Ok(());
    };
    custom.retain(|name, _| name.as_bytes() == ORIGINAL_HASHES.as_bytes());
    item.components.retain(|it| std::ptr::eq(it.kind, &CUSTOM_DATA));
    Ok(())
}

/// `updateItemDataComponentTypeIds`. A component without a new id has -1 until all steps of an item had a chance to replace it.
pub(crate) fn update_ids(rules: Rules, item: &mut Item, to_client: bool) {
    item.components.set_lookup(lookup(rules, to_client));
    let Some(components) = &rules.data().data_components else { return };
    let ids = if to_client { Some(&components.ids) } else { components.back.as_ref() };
    for entry in item.components.iter_mut() {
        entry.id = ids.and_then(|it| it.get(entry.id)).unwrap_or(-1);
    }
}

/// `handleRewritables`
pub(crate) fn rewrite(rules: Rules, context: &mut Context<'_>, item: &mut Item, to_client: bool) -> Result<(), Error> {
    if !rules.rewrites_components() {
        return Ok(());
    }
    let (before, after) = types(rules)?;
    let components: &Components = if to_client { before } else { after }.components;
    let rewriting = Rewriting { rules, to_client };
    for entry in item.components.iter_mut() {
        match (&mut entry.data, &entry.kind.content) {
            (Data::Items(items), _) => {
                for item in items.iter_mut().flatten() {
                    if to_client { self::to_client(rules, context, item, false) } else { to_server(rules, context, item) }?;
                }
            }
            (Data::Bytes(bytes), Content::Value(shape)) if entry.kind.is_rewritable => {
                let mut new = Vec::with_capacity(bytes.len());
                let live = RefCell::new(&mut *context);
                let copying = Copying { components, rewriting: Some(&rewriting), texts: None, context: Some(&live) };
                shape.copy(&mut Input::new(bytes, Input::CLIENTBOUND_DEPTH), &mut new, &copying)?;
                *bytes = new;
            }
            _ => {}
        }
    }
    Ok(())
}

/// `handleItemDataComponentsToClient`
pub(crate) fn data_to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    texts_to_client(rules, context, item)?;
    move_keys(rules, item, true)
}

/// The names and the lore
pub(crate) fn texts_to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    let is_shared = has_shared_name(item)?;
    for (kind, name) in [(&ITEM_NAME, "item_name"), (&CUSTOM_NAME, "custom_name")] {
        if let Some(before) = change_texts(rules, context, item, kind)?
            && let Some(before) = read_tag(&before)?
        {
            save(rules, item, name, before)?;
        }
        if is_shared && kind.name == ITEM_NAME.name {
            let shared = bytes_of(item, &ITEM_NAME).and_then(around_name);
            if let (Some(shared), Some(Data::Bytes(custom))) = (shared, item.components.get_mut(&CUSTOM_NAME)) {
                *custom = shared;
            }
        }
    }
    change_texts(rules, context, item, &LORE)?;
    Ok(())
}

fn bytes_of<'a>(item: &'a Item, kind: &'static Component) -> Option<&'a [u8]> {
    match item.components.get(kind)? {
        Data::Bytes(bytes) => Some(bytes),
        _ => None,
    }
}

/// What 1.21 to 1.21.2 makes of the name of an item so that its client shows it: `{italic: false, text: "", extra: [name]}`
fn around_name(name: &[u8]) -> Option<Vec<u8>> {
    let (kind, value) = name.split_first()?;
    let before: &[u8] = b"\x0a\x01\0\x06italic\0\x08\0\x04text\0\0\x09\0\x05extra";
    Some([before, &[*kind], &1_i32.to_be_bytes(), value, &[0]].concat())
}

/// Whether both names are the same object in Java. A step that changes the first has changed the second too then, and so there
/// is nothing that it would have to save of the second.
fn has_shared_name(item: &mut Item) -> Result<bool, Error> {
    let (Some(name), Some(custom)) = (bytes_of(item, &ITEM_NAME), bytes_of(item, &CUSTOM_NAME)) else { return Ok(false) };
    if custom.len() <= name.len() || around_name(name).as_deref() != Some(custom) {
        return Ok(false);
    }
    let data = item.components.compound(&CUSTOM_DATA)?;
    Ok(data.is_some_and(|it| it.get("VV|Protocol1_21To1_21_2|remove_custom_name").is_some()))
}

/// `handleItemDataComponentsToServer`
pub(crate) fn data_to_server(rules: Rules, item: &mut Item) -> Result<(), Error> {
    move_keys(rules, item, false)
}

/// Gives back what the component was if it has changed
fn change_texts(rules: Rules, context: &mut Context<'_>, item: &mut Item, kind: &'static Component) -> Result<Option<Vec<u8>>, Error> {
    let components: &Components = types(rules)?.0.components;
    let (Some(Data::Bytes(bytes)), Content::Value(shape)) = (item.components.get_mut(kind), &kind.content) else { return Ok(None) };
    let mut new = Vec::with_capacity(bytes.len());
    let live = RefCell::new(context);
    let copying = Copying { components, rewriting: None, texts: Some(rules), context: Some(&live) };
    shape.copy(&mut Input::new(bytes, Input::CLIENTBOUND_DEPTH), &mut new, &copying)?;
    Ok((*bytes != new).then(|| std::mem::replace(bytes, new)))
}

/// `replaceAnnoyingKeys`
fn move_keys(rules: Rules, item: &mut Item, to_client: bool) -> Result<(), Error> {
    let (before, after) = types(rules)?;
    let (from, to) = if to_client { (before, after) } else { (after, before) };
    let from_components: &Components = from.components;
    for (from, to) in from.keys.iter().zip(to.keys) {
        item.components.replace(from, to, lookup(rules, to_client), |data| match data {
            Data::Bytes(bytes) => Ok(Data::Bytes(move_value(from, to, bytes, from_components)?)),
            data => Ok(data),
        })?;
    }
    Ok(())
}

/// The part of `BackwardsStructuredItemRewriter.backupInconvertibleData` for items that the client doesn't have
pub(crate) fn back_up_mapped(rules: Rules, context: &Context<'_>, item: &mut Item) -> Result<(), Error> {
    let Some(model) = rules.data().custom_models.as_ref().and_then(|it| it.get(item.id)) else { return Ok(()) };
    let ids = lookup(rules, true);
    let name = rules.data().items.as_ref().and_then(|it| it.name(item.id)).ok_or(NO_ITEMS)?;
    let id = item.id;
    custom_tag(item, ids)?.put(backup_name(rules, "id"), Tag::Int(id));
    if context.route().client() >= ProtocolVersion::V1_21_4 {
        add_model_data(rules, item, model, &full_name(name))?;
    } else if !item.components.has(&CUSTOM_MODEL_DATA1_20_5) {
        item.components.set(&CUSTOM_MODEL_DATA1_20_5, number_data(model), ids);
    }
    if !item.components.has(&CUSTOM_NAME) {
        let mut text = Compound::new();
        text.put("color", Tag::String("white".into()));
        text.put("translate", Tag::String(format!("vb.item.{name}").into()));
        text.put("fallback", Tag::String(mapped_name(rules, name).into()));
        text.put("italic", Tag::Byte(0));
        item.components.set(&CUSTOM_NAME, tag_data(&Tag::Compound(text))?, ids);
        custom_tag(item, ids)?.put(backup_name(rules, "added_custom_name"), Tag::Byte(1));
    }
    Ok(())
}

/// How an item is called that the client doesn't have: with the version that it is from
pub(crate) fn mapped_name(rules: Rules, name: &str) -> String {
    let mut text = rules.server_version().to_owned();
    for word in name.split('_') {
        let mut letters = word.chars();
        text.push(' ');
        text.extend(letters.next().into_iter().flat_map(char::to_uppercase).chain(letters));
    }
    text
}

/// `addCustomModelData`: resource packs can look for the name of the item
fn add_model_data(rules: Rules, item: &mut Item, model: i32, name: &str) -> Result<(), Error> {
    let ids = lookup(rules, true);
    let Some(data) = item.components.bytes(&CUSTOM_MODEL_DATA1_21_4).map(<[u8]>::to_vec) else {
        let mut bytes = vec![1];
        bytes.extend((model as f32).to_be_bytes());
        bytes.extend([0, 1]);
        Text::MAX.write(&mut bytes, &name.to_owned())?;
        bytes.push(0);
        item.components.set(&CUSTOM_MODEL_DATA1_21_4, Data::Bytes(bytes), ids);
        let custom = custom_tag(item, ids)?;
        custom.put(MODEL_DATA_MARKER, Tag::Byte(1));
        custom.put(backup_name(rules, "added_custom_model_data"), Tag::Byte(1));
        return Ok(());
    };
    if custom_tag(item, ids)?.contains(MODEL_DATA_MARKER) {
        return Ok(());
    }
    let new = change_strings(rules, &data, |strings| strings.push(name.to_owned()))?;
    item.components.set(&CUSTOM_MODEL_DATA1_21_4, Data::Bytes(new), ids);
    let custom = custom_tag(item, ids)?;
    custom.put(MODEL_DATA_MARKER, Tag::Byte(1));
    custom.put(backup_name(rules, "injected_custom_model_data"), Tag::String(name.into()));
    Ok(())
}

/// Changes the strings in the data of a custom model
fn change_strings(rules: Rules, data: &[u8], change: impl FnOnce(&mut Vec<String>)) -> Result<Vec<u8>, Error> {
    let Content::Value(shape) = &CUSTOM_MODEL_DATA1_21_4.content else { return Err(NO_ITEMS.into()) };
    let mut new = Vec::new();
    let mut change = Some(change);
    for (name, bytes) in fields(shape, data, types(rules)?.1.components)? {
        match change.take_if(|_| name == Some("strings")) {
            Some(change) => {
                let mut input = Input::new(bytes, 0);
                let mut strings =
                    (0..VarInt::get_length(&mut input)?).map(|_| Text::MAX.read(&mut input)).collect::<Result<Vec<_>, _>>()?;
                change(&mut strings);
                VarInt::put_length(&mut new, strings.len())?;
                strings.iter().try_for_each(|it| Text::MAX.write(&mut new, it))?;
            }
            None => new.extend_from_slice(bytes),
        }
    }
    Ok(new)
}

/// Whether nothing but our mark is left of the custom data
fn is_ours(custom: &Compound) -> bool {
    custom.len() == 1 && custom.contains(MARKER)
}

/// `removeCustomTag`, for custom data that are in the item
pub(crate) fn remove_if_ours(components: &mut Entries) -> Result<(), Error> {
    if components.compound(&CUSTOM_DATA)?.is_some_and(|it| is_ours(it)) {
        components.remove(&CUSTOM_DATA);
    }
    Ok(())
}

/// The same for custom data that are taken out of it meanwhile
pub(crate) fn remove_custom(components: &mut Entries, custom: &Compound) {
    if is_ours(custom) {
        components.remove(&CUSTOM_DATA);
    }
}

/// `restoreBackupData`. The custom data are not in the item meanwhile, only their place.
fn restore(rules: Rules, item: &mut Item, mut custom: Compound) -> Result<(), Error> {
    let ids = lookup(rules, false);
    let hashes = custom.remove(ORIGINAL_HASHES);
    if take(rules, &mut custom, "added_custom_name").is_some() {
        item.components.remove(&CUSTOM_NAME);
    } else if let Some(name) = take(rules, &mut custom, "custom_name") {
        item.components.set(&CUSTOM_NAME, tag_data(&name)?, ids);
    }
    if let Some(name) = take(rules, &mut custom, "item_name") {
        item.components.set(&ITEM_NAME, tag_data(&name)?, ids);
    }
    if rules.is_backwards() {
        restore_mapped(rules, item, &mut custom)?;
    }
    if let Some(hashes) = hashes.filter(|_| rules.keeps_hashes()) {
        custom.put(ORIGINAL_HASHES, hashes);
        if !item.components.has(&CUSTOM_DATA) {
            item.components.set(&CUSTOM_DATA, Data::Compound(Compound::new()), ids);
            custom.put(MARKER, Tag::Byte(1));
        }
    }
    rules.restore_item(item, &mut custom)?;
    if is_ours(&custom) {
        item.components.remove(&CUSTOM_DATA);
    } else if let Some(place) = item.components.compound(&CUSTOM_DATA)? {
        *place = custom;
    }
    Ok(())
}

/// The part of `BackwardsStructuredItemRewriter.restoreBackupData` for items that the client doesn't have
fn restore_mapped(rules: Rules, item: &mut Item, custom: &mut Compound) -> Result<(), Error> {
    if let Some(Tag::Int(id)) = take(rules, custom, "id") {
        item.set_id(id)?;
        if is_ours(custom) {
            item.components.remove(&CUSTOM_DATA);
        }
    }
    if let Some(Tag::String(injected)) = take(rules, custom, "injected_custom_model_data") {
        custom.remove(MODEL_DATA_MARKER);
        if let Some(data) = item.components.bytes(&CUSTOM_MODEL_DATA1_21_4) {
            let new = change_strings(rules, data, |strings| {
                if let Some(index) = strings.iter().position(|it| injected == it.as_str()) {
                    strings.remove(index);
                }
            })?;
            item.components.set(&CUSTOM_MODEL_DATA1_21_4, Data::Bytes(new), lookup(rules, false));
        }
    } else if take(rules, custom, "added_custom_model_data").is_some() {
        custom.remove(MODEL_DATA_MARKER);
        item.components.remove(&CUSTOM_MODEL_DATA1_21_4);
    }
    Ok(())
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/item/ItemHasherBase.java
fn hash_item(rules: Rules, context: &mut Context<'_>, item: &Item, is_after: bool) -> Result<HashedItem, Error> {
    let (before, after) = types(rules)?;
    let components: &Components = if is_after { after } else { before }.components;
    let hashing = Hashing { data: rules.data(), is_mapped: is_after, components, synced: &context.world().registries };
    let mut hashed = HashedItem::new(item.id, item.amount);
    for entry in item.components.iter() {
        match entry.data {
            Data::Removed => hashed.put_removed(entry.id),
            _ => hashed.put(entry.id, hash::component(entry, &hashing)? as i32),
        }
    }
    Ok(hashed)
}

/// `hashItemIfNeeded`: what the server will compare with. `None` if a step before this one has already remembered it.
fn hash_if_needed(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<Option<HashedItem>, Error> {
    let amount = item.amount;
    if let Some(Tag::Compound(original)) = item.components.compound(&CUSTOM_DATA)?.and_then(|it| it.get(ORIGINAL_HASHES)) {
        let step = original.get("backup_tag").and_then(Tag::as_text).and_then(|it| context.hashing_step(&it.to_utf8()));
        if !context.is_nearest_hashing(rules) {
            if step.is_some() {
                return Ok(None);
            }
        } else if let Some(step) = step
            && let Some(found) = read_original(step, original, amount)
        {
            return Ok(Some(found));
        }
    }
    hash_item(rules, context, item, false).map(Some)
}

/// `originalHashedItemFromBackup`: what a step on the way to the client has written into its custom data
pub(crate) fn original_of(rules: Rules, context: &Context<'_>, item: &mut Item) -> Result<Option<HashedItem>, Error> {
    let amount = item.amount;
    let Some(Tag::Compound(original)) = item.components.compound(&CUSTOM_DATA)?.and_then(|it| it.get(ORIGINAL_HASHES)) else {
        return Ok(None);
    };
    let step = original.get("backup_tag").and_then(Tag::as_text).and_then(|it| context.hashing_step(&it.to_utf8()));
    let mut found = step.and_then(|it| read_original(it, original, amount));
    if let Some(it) = &mut found
        && it.original_of == Some(rules.backup_name())
    {
        // The steps from here to the server handle it as any other
        it.original_of = None;
    }
    Ok(found)
}

/// `backedUpOriginalHashes`
fn read_original(step: Rules, original: &Compound, amount: i32) -> Option<HashedItem> {
    let &Tag::Int(id) = original.get("id")? else { return None };
    let data = step.data();
    let is_in = |id: i32, size: u32| u32::try_from(id).is_ok_and(|it| it < size);
    if !is_in(id, data.items.as_ref()?.ids.size) {
        return None;
    }
    let components = data.data_components.as_ref()?.ids.size;
    let mut item = HashedItem::new(id, amount).original_of(step.backup_name());
    for (name, hash) in original.iter() {
        if let Tag::Int(hash) = hash
            && name != "id"
        {
            item.put(name.to_utf8().parse().ok().filter(|&it| is_in(it, components))?, *hash);
        }
    }
    if let Some(Tag::IntArray(removed)) = original.get("removed") {
        for &id in removed {
            item.put_removed(Some(id).filter(|&it| is_in(it, components))?);
        }
    }
    Some(item)
}

/// `storeOriginalHashedItemIfNeeded`, after everything else has changed
fn store_original(rules: Rules, context: &mut Context<'_>, item: &mut Item, original: HashedItem) -> Result<(), Error> {
    if !original.has_components() && !rules.stores_all_hashes() {
        return Ok(());
    }
    if original.original_of.is_some() {
        let custom = item.components.compound(&CUSTOM_DATA)?.map(|it| hash::custom_data(it) as i32).ok_or(NO_ITEMS)?;
        context.connection.original_items.put(custom, original);
        return Ok(());
    }
    if !rules.stores_all_hashes() {
        let mut hashed = hash_item(rules, context, item, true)?;
        if let Some(components) = &rules.data().data_components
            && !components.ids.is_identity()
            && let Some(back) = &components.back
        {
            hashed.update_ids(back);
        }
        if hashed.has_same_components(&original) {
            return Ok(());
        }
    }
    // `storeOriginalHashedItemInTag`
    let mut tag = Compound::new();
    tag.put("id", Tag::Int(original.id));
    tag.put("backup_tag", Tag::String(rules.backup_name().into()));
    for (id, hash) in original.hashes() {
        tag.put(id.to_string(), Tag::Int(*hash));
    }
    tag.put("removed", Tag::IntArray(original.removed().into()));
    let custom = custom_tag(item, lookup(rules, true))?;
    custom.put(ORIGINAL_HASHES, Tag::Compound(tag));
    if context.is_nearest_hashing(rules) {
        let hash = hash::custom_data(custom) as i32;
        context.connection.original_items.put(hash, original.original_of(rules.backup_name()));
    }
    Ok(())
}

/// `handleHashedItem`: what the client says it has, as the server knows it
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/ItemRewriter.java
pub(crate) fn hashed_to_server(rules: Rules, context: &mut Context<'_>, item: &mut HashedItem) -> Result<(), Error> {
    let is_own = |it: &HashedItem| it.original_of == Some(rules.backup_name());
    if item.original_of.is_some() {
        if is_own(item) {
            item.original_of = None;
        }
        return Ok(());
    }
    rules.handle_hashed_item(context, item)?;
    let data = rules.data();
    if let Some(components) = &data.data_components {
        if let Some(back) = components.back.as_ref().filter(|_| !components.ids.is_identity()) {
            item.update_ids(back);
        }
        let custom = components.id("custom_data").and_then(|it| item.hash(it));
        let original = custom.filter(|_| context.is_nearest_hashing(rules));
        if let Some(mut original) = original.and_then(|it| context.connection.original_items.get(it, item)) {
            if is_own(&original) {
                original.original_of = None;
            }
            *item = original;
            return Ok(());
        }
    }
    if data.items.is_some() {
        item.id = Rewriting { rules, to_client: false }.id(Role::Item, item.id).unwrap_or(-1);
    }
    Ok(())
}
