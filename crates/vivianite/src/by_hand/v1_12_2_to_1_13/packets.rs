//! What a server of 1.12.2 doesn't send, and packets that Java writes in a way of its own
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/data/RecipeData.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/provider/PaintingProvider.java

use crate::data::tables::{RECIPES_1_13, TAGS_1_13};
use crate::java::namespaced;
use crate::json::Json;
use crate::packets::clientbound_play_1_13::{COMMANDS, UPDATE_RECIPES, UPDATE_TAGS};
use crate::rewriter::text::{WRONG_JSON, text_of};
use crate::types::{BYTE, STRING, UUID, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, ProtocolVersion, Wrapper, java};

/// The paintings in the order of their ids
const PAINTINGS: [&str; 26] = [
    "kebab",
    "aztec",
    "alban",
    "aztec2",
    "bomb",
    "plant",
    "wasteland",
    "pool",
    "courbet",
    "sea",
    "sunset",
    "creebet",
    "wanderer",
    "graham",
    "match",
    "bust",
    "stage",
    "void",
    "skullandroses",
    "wither",
    "fighters",
    "pointer",
    "pigscene",
    "burningskull",
    "skeleton",
    "donkeykong",
];

// Instead of: WorldPacketRewriter1_13.register/1 ADD_PAINTING #f96b6ee9
pub(crate) fn painting(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(UUID)?;
    let name = namespaced(&java::lower_case(&wrapper.read(STRING)?));
    let id = PAINTINGS.iter().position(|it| namespaced(it) == name).unwrap_or(0);
    wrapper.write(VAR_INT, id as i32);
    Ok(())
}

/// Java reads the whole answer and writes it again, unless it can't read it
// Instead of: Protocol1_12_2To1_13.registerPackets/0 STATUS_RESPONSE #63342095
pub(crate) fn status(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let status = wrapper.passthrough(STRING)?;
    let mut json = match Json::parse_all(status) {
        Err(error) if java::is_caught(&error, true) => return Ok(()),
        result => result?.ok_or(java::NULL)?,
    };
    let Json::Object(object) = &mut json else { return Err(WRONG_JSON.into()) };
    if let Some(icon) = object.get("favicon") {
        let icon = text_of(icon)?.replace('\n', "");
        object.put("favicon", Json::Text(icon.into()));
    }
    status.clear();
    json.write_for_html(status);
    Ok(())
}

/// The commands say that the server has to be asked for everything, and the tags are always the same
// Instead of: Protocol1_12_2To1_13.SEND_DECLARE_COMMANDS_AND_TAGS/0 #10245ca0
pub(crate) fn commands_and_tags(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut commands = Wrapper::new(COMMANDS);
    commands.write(VAR_INT, 2);
    // The root, with the other one behind it
    commands.write(BYTE, 0);
    commands.write(VAR_INT_ARRAY_PRIMITIVE, vec![1]);
    // A greedy text that the server completes
    commands.write(BYTE, 0x02 | 0x04 | 0x10);
    commands.write(VAR_INT_ARRAY_PRIMITIVE, Vec::new());
    for text in ["args", "brigadier:string"] {
        commands.write(STRING, text.into());
    }
    commands.write(VAR_INT, 2);
    commands.write(STRING, "minecraft:ask_server".into());
    commands.write(VAR_INT, 0);
    wrapper.add_follower(context.step, commands);

    let tags = Wrapper::with_contents(UPDATE_TAGS, TAGS_1_13);
    // Then they belong to the configuration, whose registries can need them
    if context.route().client() >= ProtocolVersion::V1_20_5 {
        context.send(tags)
    } else {
        wrapper.add_follower(context.step, tags);
        Ok(())
    }
}

// Instead of: Protocol1_12_2To1_13.writeDeclareRecipes/1 #d6e53d69
pub(crate) fn recipes(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    *wrapper = Wrapper::with_contents(UPDATE_RECIPES, RECIPES_1_13);
    Ok(())
}

/// The version before 1.13 needs the slash, and to know that nobody looks at a block
// Instead of: Protocol1_12_2To1_13.registerPackets/0 COMMAND_SUGGESTION #b57181dd
pub(crate) fn suggestion(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    use crate::generated::v1_12_2_to_1_13::protocol_storables1_13::ProtocolStorables1_13;
    let id = wrapper.read(VAR_INT)?;
    let input = wrapper.read(STRING)?;
    wrapper.write(STRING, format!("/{input}"));
    wrapper.write(crate::types::BOOLEAN, false);
    wrapper.write(crate::types::OPTIONAL_POSITION1_8, None);
    let tracker = &mut context.storage::<ProtocolStorables1_13>()?.tab_complete_tracker;
    tracker.transaction_id = id;
    tracker.input_ = Some(input);
    Ok(())
}
