use crate::rewriter::chat::ReceivedMessages;
use crate::types::PlayerMessageSignature;
use crate::{Context, Error};

// Instead of: ReceivedMessagesStorage.add/1 #cb77e1c0
pub(crate) fn add(context: &mut Context<'_>, signature: &PlayerMessageSignature) -> Result<(), Error> {
    context.storage::<ReceivedMessages>()?.add(signature.clone())
}

// Instead of: ReceivedMessagesStorage.lastSignatures/0 #b7084958
pub(crate) fn last_signatures(context: &mut Context<'_>) -> Result<Vec<PlayerMessageSignature>, Error> {
    Ok(context.storage::<ReceivedMessages>()?.last().to_vec())
}

// Instead of: ReceivedMessagesStorage.tickUnacknowledged/0 #708b7590
pub(crate) fn tick_unacknowledged(context: &mut Context<'_>) -> Result<i32, Error> {
    Ok(context.storage::<ReceivedMessages>()?.tick_unacknowledged())
}

// Instead of: ReceivedMessagesStorage.resetUnacknowledgedCount/0 #fb876f1b
pub(crate) fn reset_unacknowledged_count(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<ReceivedMessages>()?.reset_unacknowledged();
    Ok(())
}
