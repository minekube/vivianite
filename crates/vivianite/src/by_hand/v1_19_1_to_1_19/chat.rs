use crate::Context;
use crate::Error;
use crate::json::Json;
use crate::rewriter::chat::{ChatTypes, decorate};
use crate::rewriter::{Rules, nbt};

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
    let Some(mut chat_type) = context.storage::<ChatTypes>()?.get(id)? else { return Ok(None) };
    let element = nbt::compound(&mut chat_type, "element").ok_or(crate::java::NULL)?;
    let Some(chat) = nbt::compound(element, "chat") else { return Ok(None) };
    decorate(chat, sender, target, message).map(Some)
}
