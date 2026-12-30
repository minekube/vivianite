//! Dialogs for clients that don't know them: they see chests and anvils, whose items they click

mod dialog;
mod input;
mod parts;
pub(crate) mod storage;
mod text;
mod uri;
mod view;

use crate::generated::v1_21_6_to_1_21_5::RULES;
use crate::java::NULL;
use crate::key::strip_minecraft_namespace;
use crate::nbt::Tag;
use crate::types::{
    BOOLEAN, BYTE, Holder, RegistryEntry, SHORT, STRING, TRUSTED_COMPOUND_TAG, TRUSTED_COMPOUND_TAG_HOLDER, TRUSTED_TAG, VAR_INT,
};
use crate::{Context, Error, Wrapper, rewriter};
use std::collections::HashMap;
use storage::{Dialogs, NewLinks, shared};
use view::Views;

/// The dialogs of the server, which the client never gets to see
// Instead of: RegistryDataRewriter1_21_6.handle/3 #5cd606f3
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/rewriter/RegistryDataRewriter1_21_6.java
pub(crate) fn handle_registry(context: &mut Context<'_>, name: &str, entries: Vec<RegistryEntry>) -> Result<Vec<RegistryEntry>, Error> {
    let entries = rewriter::registry::handle(RULES, context, name, entries)?;
    if strip_minecraft_namespace(name) != "dialog" {
        return Ok(entries);
    }
    // The same tags as in the packet in Java, so their texts are changed too. The packet itself is cancelled.
    let names = entries.iter().map(|it| strip_minecraft_namespace(&it.key).into()).collect::<Vec<String>>();
    let tags = names.iter().cloned().zip(entries).filter_map(|(name, it)| Some((name, it.tag.filter(|it| it.as_compound().is_some())?)));
    let registry = tags.map(|(name, tag)| (name, shared(tag))).collect::<HashMap<_, _>>();
    storage::of(context)?.set_registry(names, registry);
    Ok(Vec::new())
}

// Instead of: Protocol1_21_6To1_21_5.registerPackets/0 SHOW_DIALOG #bcc41012
pub(crate) fn show_dialog(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let source = match wrapper.read(TRUSTED_COMPOUND_TAG_HOLDER)? {
        Holder::Direct(tag) => shared(Tag::Compound(tag.ok_or(NULL)?)),
        Holder::Id(id) => storage::of(context)?.by_id(id)?,
    };
    Views::with(context, |it| it.open_from(&source))
}

/// It isn't shown, but what is wrong with it is an error
// Instead of: Protocol1_21_6To1_21_5.registerPackets/0 CONFIGURATION/SHOW_DIALOG #5af1a085
pub(crate) fn show_dialog_in_configuration(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let source = shared(Tag::Compound(wrapper.read(TRUSTED_COMPOUND_TAG)?.ok_or(NULL)?));
    Views::with(context, |it| it.open_from(&source))
}

// Instead of: Protocol1_21_6To1_21_5.clearDialog/1 #0d86f918
pub(crate) fn clear_dialog(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    Views::with_open(context, Views::close)
}

// Instead of: Protocol1_21_6To1_21_5.storeServerLinks/1 #bd5eac10
pub(crate) fn store_server_links(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut links = NewLinks::default();
    let length = *wrapper.passthrough(VAR_INT)?;
    NewLinks::check(length)?;
    for _ in 0..length {
        if *wrapper.passthrough(BOOLEAN)? {
            links.add_known(*wrapper.passthrough(VAR_INT)?);
        } else {
            links.add(wrapper.passthrough(TRUSTED_TAG)?.clone());
        }
        wrapper.passthrough(STRING)?;
    }
    storage::of(context)?.links = Some(links.finish());
    Ok(())
}

/// A command that this step has made up for a click on a text does what the click should do
// Instead of: Protocol1_21_6To1_21_5.handleClickEvents/1 #eff610d0
pub(crate) fn handle_click_events(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let command = wrapper.passthrough(STRING)?;
    if let Some(event) = context.known_storage::<Dialogs>().and_then(|it| it.events.get(command)) {
        Views::with(context, |it| it.handle_event(&event))?;
        wrapper.cancel();
    }
    Ok(())
}

// Instead of: Protocol1_21_6To1_21_5.registerPackets/0 CONTAINER_CLOSE #1f0b5340
pub(crate) fn container_close(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    if Views::with_open(context, Views::close_by_client)? {
        wrapper.cancel();
    }
    Ok(())
}

// Instead of: Protocol1_21_6To1_21_5.registerPackets/0 RENAME_ITEM #68b768b9
pub(crate) fn rename_item(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    Views::with_open(context, |it| {
        if it.is_anvil()? {
            wrapper.cancel();
            it.enter(&wrapper.read(STRING)?)?;
        }
        Ok(())
    })
}

// Instead of: Protocol1_21_6To1_21_5.registerPackets/0 CONTAINER_CLICK #345d6c04
pub(crate) fn container_click(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (container, mode) = (*wrapper.get(VAR_INT, 0)?, *wrapper.get(VAR_INT, 2)?);
    let (slot, button) = (*wrapper.get(SHORT, 0)?, *wrapper.get(BYTE, 0)?);
    if Views::with_open(context, |it| it.click(container, slot, button, mode))? {
        wrapper.cancel();
    }
    Ok(())
}
