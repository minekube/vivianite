//! How a message in the chat looks, which since 1.19 the server describes

use std::collections::BTreeMap;

use crate::java::{self, NULL};
use crate::json::Json;
use crate::nbt::{Compound, Tag};
use crate::queued::Packed;
use crate::text::{Argument, Content, SerializerVersion};
use crate::types::{self, PlayerMessageSignature};
use crate::{Error, ErrorKind, Wrapper};

/// What the server has said, or the types of vanilla while it has said nothing
#[derive(Debug, Clone, Default)]
pub(crate) struct ChatTypes(BTreeMap<i32, Packed>);

impl ChatTypes {
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn add(&mut self, id: i32, chat_type: &Compound) -> Result<(), Error> {
        self.0.insert(id, Packed::new(chat_type.clone())?);
        Ok(())
    }

    pub(crate) fn get(&self, id: i32, vanilla: &[u8]) -> Result<Option<Compound>, Error> {
        if self.0.is_empty() {
            return of_vanilla(id, vanilla);
        }
        self.0.get(&id).map(Packed::tag).transpose()
    }
}

/// `MappingData1_19.chatType`
fn of_vanilla(id: i32, file: &[u8]) -> Result<Option<Compound>, Error> {
    let file = java::file(file)?.ok_or(NULL)?;
    let Some(Tag::List(values)) = file.get("values") else { return Err(NULL.into()) };
    Ok(values.tags().iter().filter_map(Tag::as_compound).find(|it| it.get("id").and_then(Tag::as_i32) == Some(id)).cloned())
}

/// The last signed messages of five players, which a client of 1.19.1 says it has seen
#[derive(Debug, Clone, Default)]
pub(crate) struct ReceivedMessages {
    signatures: Vec<PlayerMessageSignature>,
    unacknowledged: i32,
}

impl ReceivedMessages {
    const PLAYERS: usize = 5;
    /// Those of vanilla have 256 bytes
    const MAX_SIGNATURE: usize = 4096;

    /// Puts it in front of the others, instead of an older one of the same player. Java also asks whether it is the same as the last one,
    /// but no two are for it.
    pub(crate) fn add(&mut self, signature: PlayerMessageSignature) -> Result<(), Error> {
        if signature.signature_bytes.len() > Self::MAX_SIGNATURE {
            return Err(ErrorKind::Limit("a signature").into());
        }
        let place = self.signatures.iter().position(|it| it.uuid == signature.uuid);
        self.signatures.insert(0, signature);
        match place {
            Some(place) => drop(self.signatures.remove(place + 1)),
            None => self.signatures.truncate(Self::PLAYERS),
        }
        Ok(())
    }

    pub(crate) fn last(&self) -> &[PlayerMessageSignature] {
        &self.signatures
    }

    /// Gives the number before
    pub(crate) fn tick_unacknowledged(&mut self) -> i32 {
        let before = self.unacknowledged;
        self.unacknowledged += 1;
        before
    }

    pub(crate) fn reset_unacknowledged(&mut self) {
        self.unacknowledged = 0;
    }
}

/// Puts together what the client would. Java also reads a style, but does nothing with it.
// Instead of `Protocol1_19To1_19_1.translatabaleComponentFromTag`
pub(crate) fn decorate(tag: &Compound, sender: &Json, target: Option<&Json>, message: &Json) -> Result<Json, Error> {
    let Some(Tag::String(key)) = tag.get("translation_key") else { return Err(NULL.into()) };
    let mut arguments = Vec::new();
    if let Some(Tag::List(parameters)) = tag.get("parameters") {
        for parameter in parameters.tags() {
            // A list of something else counts as none
            let Tag::String(parameter) = parameter else { break };
            let argument = match &*parameter.to_utf8() {
                "sender" => sender,
                "content" => message,
                "team_name" | "target" => target.ok_or(NULL)?,
                _ => continue,
            };
            arguments.push(SerializerVersion::V1_18.read_json(argument)?.map_or(Argument::Null, Argument::Component));
        }
    }
    SerializerVersion::V1_18.to_json(&Content::translation(key.clone(), arguments).into())
}

/// Velocity can send the key of a player since its version 2, which is one for another version of the game. Version 1 has none.
pub(crate) fn ask_without_key(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    wrapper.passthrough(types::VAR_INT)?;
    if wrapper.passthrough(types::STRING)? != "velocity:player_info" {
        return Ok(());
    }
    let mut data = wrapper.read(types::REMAINING_BYTES)?;
    match data.as_mut_slice() {
        // Java's bytes have a sign
        [version] if (2..=127).contains(version) => *version = 1,
        [] => data = vec![1],
        _ => {}
    }
    wrapper.write(types::REMAINING_BYTES, data);
    Ok(())
}
