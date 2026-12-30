//! Packets that have texts in them
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/ComponentRewriterBase.java

use super::Rules;
use super::text::{passthrough as text, passthrough_json, passthrough_optional as optional_text};
use crate::generated::api::chat_type;
use crate::protocol::Registry;
use crate::types::{
    BIT_SET, BOOL_OPTIONAL_VAR_INT, BOOLEAN, BYTE, LONG, OPTIONAL_SIGNATURE_BYTES, PROFILE_ACTIONS_ENUM1_21_4, PROFILE_KEY,
    PROFILE_PROPERTY_ARRAY, SIGNATURE_BYTES, STRING, UUID, VAR_INT,
};
use crate::{Context, Error, PacketType, Wrapper};

/// Reads a packet and changes the texts in it
type Read = fn(Rules, &mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error>;

fn register(registry: &mut Registry, rules: Rules, packet: PacketType, read: Read) {
    registry.register(packet, move |wrapper, context| read(rules, wrapper, context));
}

macro_rules! packets {
    ($($name:ident: $read:expr;)*) => {
        $(pub(crate) fn $name(registry: &mut Registry, rules: Rules, packet: PacketType) {
            register(registry, rules, packet, $read);
        })*
    };
}

packets! {
    register_component: text;
    register_login_disconnect: passthrough_json;
    register_tab_list: |rules, wrapper, context| {
        text(rules, wrapper, context)?;
        text(rules, wrapper, context)
    };
    register_boss_event: |rules, wrapper, context| {
        wrapper.passthrough(UUID)?;
        if matches!(*wrapper.passthrough(VAR_INT)?, 0 | 3) {
            text(rules, wrapper, context)?;
        }
        Ok(())
    };
    register_set_objective: |rules, wrapper, context| {
        wrapper.passthrough(STRING)?; // Name
        if matches!(*wrapper.passthrough(BYTE)?, 0 | 2) {
            text(rules, wrapper, context)?;
        }
        Ok(())
    };
    register_set_score_1_20_3: |rules, wrapper, context| {
        wrapper.passthrough(STRING)?; // Owner
        wrapper.passthrough(STRING)?; // Objective
        wrapper.passthrough(VAR_INT)?; // Score
        optional_text(rules, wrapper, context)?;
        // A style or the text itself
        if *wrapper.passthrough(BOOLEAN)? && matches!(*wrapper.passthrough(VAR_INT)?, 1 | 2) {
            text(rules, wrapper, context)?;
        }
        Ok(())
    };
    register_set_player_team_26_2: |rules, wrapper, context| {
        wrapper.passthrough(STRING)?; // Name
        if !matches!(*wrapper.passthrough(BYTE)?, 0 | 2) {
            return Ok(());
        }
        for _ in 0..3 {
            text(rules, wrapper, context)?; // The name that is shown, what stands before and after a player
        }
        wrapper.passthrough(VAR_INT)?; // Who sees names
        wrapper.passthrough(VAR_INT)?; // Who collides
        wrapper.passthrough(BOOL_OPTIONAL_VAR_INT)?; // Color
        wrapper.passthrough(BYTE)?; // Flags
        Ok(())
    };
    register_player_info_update_1_21_4: |rules, wrapper, context| {
        let actions = wrapper.passthrough(PROFILE_ACTIONS_ENUM1_21_4)?.first().copied().unwrap_or_default();
        let has = |action: u32| actions >> action & 1 != 0;
        if !has(5) {
            return Ok(());
        }
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            wrapper.passthrough(UUID)?;
            if has(0) {
                wrapper.passthrough(STRING)?; // Name
                wrapper.passthrough(PROFILE_PROPERTY_ARRAY)?;
            }
            if has(1) && *wrapper.passthrough(BOOLEAN)? {
                wrapper.passthrough(UUID)?; // Session
                wrapper.passthrough(PROFILE_KEY)?;
            }
            if has(2) {
                wrapper.passthrough(VAR_INT)?; // Gamemode
            }
            if has(3) {
                wrapper.passthrough(BOOLEAN)?; // Listed
            }
            if has(4) {
                wrapper.passthrough(VAR_INT)?; // Latency
            }
            optional_text(rules, wrapper, context)?;
            if has(6) {
                wrapper.passthrough(VAR_INT)?; // Place in the list
            }
            if has(7) {
                wrapper.passthrough(BOOLEAN)?; // Shows the hat
            }
        }
        Ok(())
    };
    register_player_combat_kill_1_20: |rules, wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Player
        text(rules, wrapper, context)
    };
    register_disguised_chat: |rules, wrapper, context| {
        text(rules, wrapper, context)?;
        wrapper.passthrough(chat_type::TYPE)?;
        text(rules, wrapper, context)?; // Name
        optional_text(rules, wrapper, context) // Name of the target
    };
    // Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/NBTComponentRewriter.java
    register_player_chat_26_3: |rules, wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Index of all
        wrapper.passthrough(UUID)?; // Sender
        wrapper.passthrough(VAR_INT)?; // Index
        wrapper.passthrough(OPTIONAL_SIGNATURE_BYTES)?;
        wrapper.passthrough(STRING)?; // The message
        wrapper.passthrough(LONG)?; // Time
        wrapper.passthrough(LONG)?; // Salt
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            // The last messages, each with its index or as a whole
            if *wrapper.passthrough(VAR_INT)? == 0 {
                wrapper.passthrough(SIGNATURE_BYTES)?;
            }
        }
        optional_text(rules, wrapper, context)?; // The unsigned message
        if *wrapper.passthrough(VAR_INT)? == 2 {
            wrapper.passthrough(BIT_SET)?; // Which characters are hidden
        }
        wrapper.passthrough(chat_type::TYPE)?;
        text(rules, wrapper, context)?; // Name
        optional_text(rules, wrapper, context) // Name of the target
    };
}
