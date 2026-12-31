use crate::data::tables;
use crate::java::{self, NULL};
use crate::json::Json;
use crate::nbt::Compound;
use crate::rewriter::chat::{self, ChatTypes};
use crate::{Context, Error, Wrapper};

// Instead of: ChatTypeStorage.clear/0 #ba96e4fe
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ChatTypes>()?.clear();
    Ok(())
}

// Instead of: ChatTypeStorage.addChatType/2 #0f8fa0ad
pub(crate) fn add_chat_type(context: &mut Context<'_>, id: i32, chat_type: &Compound) -> Result<(), Error> {
    context.storage::<ChatTypes>()?.add(id, chat_type)
}

// Instead of: ChatTypeStorage.chatType/1 #11c8ec56
pub(crate) fn chat_type(context: &mut Context<'_>, id: i32) -> Result<Option<Compound>, Error> {
    context.storage::<ChatTypes>()?.get(id, tables::CHAT_TYPES_1_19)
}

// Instead of: Protocol1_19To1_19_1.translatabaleComponentFromTag/4 #63b5df9d
pub(crate) fn translatable(tag: &Compound, sender: &Json, target: Option<&Json>, message: &Json) -> Result<Json, Error> {
    chat::decorate(tag, sender, target, message)
}

// Instead of: ChatRegistry1_19_1.chatRegistry/0 #051498f6
pub(crate) fn chat_registry() -> Result<Compound, Error> {
    Ok(java::file(tables::CHAT_REGISTRY_1_19_1)?.ok_or(NULL)?)
}

// Instead of: Protocol1_19To1_19_1.registerPackets/0 CUSTOM_QUERY #452125ec
pub(crate) fn custom_query(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    chat::ask_without_key(wrapper)
}
