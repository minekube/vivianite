use crate::nbt::Compound;
use crate::rewriter::chat::ChatTypes;
use crate::{Context, Error};

// Instead of: ChatTypeStorage1_19_3.clear/0 #3520b237
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ChatTypes>()?.clear();
    Ok(())
}

// Instead of: ChatTypeStorage1_19_3.addChatType/2 #99c57d55
pub(crate) fn add_chat_type(context: &mut Context<'_>, id: i32, chat_type: &Compound) -> Result<(), Error> {
    context.storage::<ChatTypes>()?.add(id, chat_type)
}
