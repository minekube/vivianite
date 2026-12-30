//! The commands that the client can complete
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/CommandRewriter.java

use super::{Rules, full_name};
use crate::key::strip_minecraft_namespace;
use crate::protocol::Registry;
use crate::types::{BOOLEAN, BYTE, DOUBLE, FLOAT, INT, LONG, STRING, STRING_ARRAY, TRUSTED_OPTIONAL_TAG, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};

const UNKNOWN: ErrorKind = ErrorKind::Malformed("the type of an argument");

/// What a step or version does with commands. Java has a class that inherits from `CommandRewriter` for each.
#[derive(Clone, Copy)]
pub(crate) struct Commands {
    /// Reads the settings of an argument, whose name is the one before the step
    pub(crate) argument: fn(&mut Wrapper<'_>, &mut Context<'_>, &str) -> Result<(), Error>,
    /// The name after the step. `None` if all of them come from the data of the step.
    pub(crate) renamed: Option<Rename>,
    pub(crate) suggestion: Handle,
    /// Stands in for an argument of a registry that the client doesn't have
    pub(crate) quotable_string: fn(Rules, &mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error>,
}

type Handle = fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error>;
type Rename = fn(&mut Wrapper<'_>, &mut Context<'_>, &str) -> Result<Option<String>, Error>;

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_19_3to1_19_4/rewriter/CommandRewriter1_19_4.java
pub(crate) const COMMANDS_1_19_4: Commands = Commands {
    argument: |wrapper, _, name| argument_1_19_4(wrapper, name),
    renamed: None,
    suggestion: |wrapper, _| wrapper.passthrough(STRING).map(|_| ()),
    quotable_string: quotable_string_1_19,
};

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/CommandRewriter26_4.java
pub(crate) const COMMANDS_26_4: Commands = Commands {
    argument: |wrapper, _, name| argument_26_4(wrapper, name),
    renamed: None,
    suggestion: |wrapper, _| {
        if *wrapper.passthrough(VAR_INT)? == 4 {
            wrapper.passthrough(STRING_ARRAY)?;
        }
        Ok(())
    },
    quotable_string: quotable_string_26_4,
};

pub(crate) fn register_1_19_4(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| handle(rules, wrapper, context, &COMMANDS_1_19_4));
}

pub(crate) fn register_26_4(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| handle(rules, wrapper, context, &COMMANDS_26_4));
}

/// Whether the ids of the arguments stay what they are, `Mappings.isIntIdIdentity`
pub(crate) fn has_same_arguments(rules: Rules) -> bool {
    rules.data().argument_types.as_ref().is_none_or(|it| it.ids.is_identity())
}

/// `handle1_19`
pub(crate) fn handle(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, commands: &Commands) -> Result<(), Error> {
    let types = rules.data().argument_types.as_ref().ok_or(UNKNOWN)?;
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        let flags = *wrapper.passthrough(BYTE)?;
        wrapper.passthrough(VAR_INT_ARRAY_PRIMITIVE)?; // Children
        if flags & 8 != 0 {
            wrapper.passthrough(VAR_INT)?; // Another node that goes on
        }
        let kind = flags & 3;
        if kind == 1 || kind == 2 {
            wrapper.passthrough(STRING)?; // Name
        }
        if kind == 2 {
            let id = wrapper.read(VAR_INT)?;
            let Some(name) = types.name(id) else {
                let (before, after) = types.names.map(|it| (it.0.len() as i32, it.1.len() as i32)).ok_or(UNKNOWN)?;
                if id < before {
                    return Err(UNKNOWN.into());
                }
                // Something of a mod
                wrapper.write(VAR_INT, after.wrapping_add(id - before));
                continue;
            };
            argument(rules, wrapper, context, commands, name)?;
            if flags & 16 != 0 {
                (commands.suggestion)(wrapper, context)?;
            }
        }
    }
    wrapper.passthrough(VAR_INT)?; // The root
    Ok(())
}

/// `handleArgumentType(String)`
pub(crate) fn new_name(rules: Rules, name: &str) -> Option<String> {
    match &rules.data().argument_types {
        Some(types) => types.new_name(name).map(full_name),
        None => Some(name.into()),
    }
}

fn argument(
    rules: Rules,
    wrapper: &mut Wrapper<'_>,
    context: &mut Context<'_>,
    commands: &Commands,
    name: &'static str,
) -> Result<(), Error> {
    let full = full_name(name);
    let new = match commands.renamed {
        Some(rename) => rename(wrapper, context, &full)?,
        None => new_name(rules, name),
    };
    let new = new.ok_or(UNKNOWN)?;
    let removed = rules.removed_registries();
    if !removed.is_empty() && matches!(name, "resource" | "resource_key" | "resource_or_tag" | "resource_or_tag_key" | "resource_selector")
    {
        let registry = wrapper.read(STRING)?;
        if removed.contains(&strip_minecraft_namespace(&registry)) {
            return (commands.quotable_string)(rules, wrapper, context);
        }
        wrapper.write(STRING, registry);
        wrapper.rewind_reader(1);
    }
    wrapper.write(VAR_INT, new_id(rules, &new));
    (commands.argument)(wrapper, context, &full)
}

/// `CommandRewriter.writeQuotableStringArgument`
pub(crate) fn quotable_string_1_19(rules: Rules, wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.write(VAR_INT, new_id(rules, "brigadier:string"));
    wrapper.write(VAR_INT, 1);
    Ok(())
}

fn quotable_string_26_4(rules: Rules, wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.write(VAR_INT, new_id(rules, "quoted_string"));
    Ok(())
}

fn new_id(rules: Rules, name: &str) -> i32 {
    rules.data().argument_types.as_ref().and_then(|it| it.mapped_id(name)).unwrap_or(-1)
}

/// Flags say whether there is a smallest and a largest value
macro_rules! bounds {
    ($wrapper:expr, $type:expr) => {{
        let flags = *$wrapper.passthrough(BYTE)?;
        for flag in [1, 2] {
            if flags & flag != 0 {
                $wrapper.passthrough($type)?;
            }
        }
    }};
}

fn argument_1_19_4(wrapper: &mut Wrapper<'_>, name: &str) -> Result<(), Error> {
    match name {
        "brigadier:double" => bounds!(wrapper, DOUBLE),
        "brigadier:float" => bounds!(wrapper, FLOAT),
        "brigadier:integer" => bounds!(wrapper, INT),
        "brigadier:long" => bounds!(wrapper, LONG),
        "brigadier:string" => _ = wrapper.passthrough(VAR_INT)?,
        "minecraft:entity" | "minecraft:score_holder" => _ = wrapper.passthrough(BYTE)?,
        "minecraft:resource"
        | "minecraft:resource_or_tag"
        | "minecraft:resource_or_tag_key"
        | "minecraft:resource_key"
        | "minecraft:resource_selector" => _ = wrapper.passthrough(STRING)?,
        "minecraft:time" => _ = wrapper.passthrough(INT)?, // The least time
        _ => {}
    }
    Ok(())
}

fn argument_26_4(wrapper: &mut Wrapper<'_>, name: &str) -> Result<(), Error> {
    match name {
        "minecraft:double" => bounds!(wrapper, DOUBLE),
        "minecraft:float" => bounds!(wrapper, FLOAT),
        "minecraft:integer" | "minecraft:time" => bounds!(wrapper, INT),
        "minecraft:long" => bounds!(wrapper, LONG),
        "minecraft:pattern" => {
            wrapper.passthrough(STRING)?;
            wrapper.passthrough(TRUSTED_OPTIONAL_TAG)?; // What the client says if it doesn't fit
        }
        "minecraft:vec2" | "minecraft:vec3" => _ = wrapper.passthrough(BOOLEAN)?, // To the middle of a block
        "minecraft:loot_table"
        | "minecraft:loot_predicate"
        | "minecraft:loot_modifier"
        | "minecraft:context_float_provider"
        | "minecraft:context_int_provider"
        | "minecraft:slot_source" => _ = wrapper.passthrough(VAR_INT)?, // In which context
        _ => return argument_1_19_4(wrapper, name),
    }
    Ok(())
}
