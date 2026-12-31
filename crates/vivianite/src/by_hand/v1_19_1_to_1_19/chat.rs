use crate::data::tables;
use crate::json::Json;
use crate::nbt::Compound;
use crate::rewriter::chat::{self, ChatTypes, ReceivedMessages, decorate};
use crate::rewriter::{Rules, nbt};
use crate::types::PlayerMessageSignature;
use crate::{Context, Error, Wrapper};

/// `None` for a message of a kind that the client doesn't show
// Instead of: Protocol1_19_1To1_19.decorateChatMessage/6 #773224e0
pub(crate) fn decorate_chat_message(
    context: &mut Context<'_>,
    _: Rules,
    id: i32,
    sender: &Json,
    target: Option<&Json>,
    message: &Json,
) -> Result<Option<Json>, Error> {
    let Some(mut chat_type) = context.storage::<ChatTypes>()?.get(id, tables::CHAT_TYPES_1_19)? else { return Ok(None) };
    let element = nbt::compound(&mut chat_type, "element").ok_or(crate::java::NULL)?;
    let Some(chat) = nbt::compound(element, "chat") else { return Ok(None) };
    decorate(chat, sender, target, message).map(Some)
}

// Instead of: ChatRegistryStorage1_19_1.clear/0 #3520b237
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ChatTypes>()?.clear();
    Ok(())
}

// Instead of: ChatRegistryStorage1_19_1.addChatType/2 #99c57d55
pub(crate) fn add_chat_type(context: &mut Context<'_>, id: i32, chat_type: &Compound) -> Result<(), Error> {
    context.storage::<ChatTypes>()?.add(id, chat_type)
}

// Instead of: ReceivedMessagesStorage.add/1 #5985ed61
pub(crate) fn add(context: &mut Context<'_>, signature: &PlayerMessageSignature) -> Result<(), Error> {
    context.storage::<ReceivedMessages>()?.add(signature.clone())
}

// Instead of: ReceivedMessagesStorage.lastSignatures/0 #d9c315dc
pub(crate) fn last_signatures(context: &mut Context<'_>) -> Result<Vec<PlayerMessageSignature>, Error> {
    Ok(context.storage::<ReceivedMessages>()?.last().to_vec())
}

// Instead of: ReceivedMessagesStorage.tickUnacknowledged/0 #f1e5e335
pub(crate) fn tick_unacknowledged(context: &mut Context<'_>) -> Result<i32, Error> {
    Ok(context.storage::<ReceivedMessages>()?.tick_unacknowledged())
}

// Instead of: ReceivedMessagesStorage.resetUnacknowledgedCount/0 #a40a2f43
pub(crate) fn reset_unacknowledged_count(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ReceivedMessages>()?.reset_unacknowledged();
    Ok(())
}

// Instead of: Protocol1_19_1To1_19.registerPackets/0 CUSTOM_QUERY #94dad797
pub(crate) fn custom_query(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    chat::ask_without_key(wrapper)
}
