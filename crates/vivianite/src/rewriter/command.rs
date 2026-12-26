//! The commands that the client can complete
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/CommandRewriter.java

use super::Rules;
use crate::key::strip_minecraft_namespace;
use crate::protocol::Registry;
use crate::types::{BOOLEAN, BYTE, DOUBLE, FLOAT, INT, LONG, STRING, STRING_ARRAY, TRUSTED_OPTIONAL_TAG, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Error, ErrorKind, PacketType, Wrapper};

const UNKNOWN: ErrorKind = ErrorKind::Malformed("the type of an argument");

/// What a step or version does with commands. Java has a class that inherits from `CommandRewriter` for each.
#[derive(Clone, Copy)]
pub(crate) struct Commands {
    /// Reads the settings of an argument, whose name has no namespace of Minecraft
    pub(crate) argument: fn(&mut Wrapper<'_>, &str) -> Result<(), Error>,
    /// Another name after the step, for an argument with this name before it
    pub(crate) renamed: fn(&mut Wrapper<'_>, &str) -> Result<Option<&'static str>, Error>,
    pub(crate) suggestion: fn(&mut Wrapper<'_>) -> Result<(), Error>,
    /// Stands in for an argument of a registry that the client doesn't have
    pub(crate) quotable_string: fn(Rules, &mut Wrapper<'_>) -> Result<(), Error>,
}

fn no_other_name(_: &mut Wrapper<'_>, _: &str) -> Result<Option<&'static str>, Error> {
    Ok(None)
}

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_19_3to1_19_4/rewriter/CommandRewriter1_19_4.java
pub(crate) const COMMANDS_1_19_4: Commands = Commands {
    argument: argument_1_19_4,
    renamed: no_other_name,
    suggestion: |wrapper| wrapper.passthrough(STRING).map(|_| ()),
    quotable_string: quotable_string_1_19,
};

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/CommandRewriter26_4.java
pub(crate) const COMMANDS_26_4: Commands = Commands {
    argument: argument_26_4,
    renamed: no_other_name,
    suggestion: |wrapper| {
        if *wrapper.passthrough(VAR_INT)? == 4 {
            wrapper.passthrough(STRING_ARRAY)?;
        }
        Ok(())
    },
    quotable_string: quotable_string_26_4,
};

pub(crate) fn register_1_19_4(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, _| handle(rules, wrapper, &COMMANDS_1_19_4));
}

pub(crate) fn register_26_4(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, _| handle(rules, wrapper, &COMMANDS_26_4));
}

/// `handle1_19`
pub(crate) fn handle(rules: Rules, wrapper: &mut Wrapper<'_>, commands: &Commands) -> Result<(), Error> {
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
            argument(rules, wrapper, commands, name)?;
            if flags & 16 != 0 {
                (commands.suggestion)(wrapper)?;
            }
        }
    }
    wrapper.passthrough(VAR_INT)?; // The root
    Ok(())
}

fn argument(rules: Rules, wrapper: &mut Wrapper<'_>, commands: &Commands, name: &'static str) -> Result<(), Error> {
    let types = rules.data().argument_types.as_ref().ok_or(UNKNOWN)?;
    let new = match (commands.renamed)(wrapper, name)? {
        Some(new) => new,
        None => types.new_name(name).ok_or(UNKNOWN)?,
    };
    let removed = rules.removed_registries();
    if !removed.is_empty() && matches!(name, "resource" | "resource_key" | "resource_or_tag" | "resource_or_tag_key" | "resource_selector")
    {
        let registry = wrapper.read(STRING)?;
        if removed.contains(&strip_minecraft_namespace(&registry)) {
            return (commands.quotable_string)(rules, wrapper);
        }
        wrapper.write(STRING, registry);
        wrapper.rewind_reader(1);
    }
    wrapper.write(VAR_INT, types.mapped_id(new).unwrap_or(-1));
    (commands.argument)(wrapper, name)
}

pub(crate) fn quotable_string_1_19(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    wrapper.write(VAR_INT, new_id(rules, "brigadier:string"));
    wrapper.write(VAR_INT, 1);
    Ok(())
}

pub(crate) fn quotable_string_26_4(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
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

pub(crate) fn argument_1_19_4(wrapper: &mut Wrapper<'_>, name: &str) -> Result<(), Error> {
    match name {
        "brigadier:double" => bounds!(wrapper, DOUBLE),
        "brigadier:float" => bounds!(wrapper, FLOAT),
        "brigadier:integer" => bounds!(wrapper, INT),
        "brigadier:long" => bounds!(wrapper, LONG),
        "brigadier:string" => _ = wrapper.passthrough(VAR_INT)?,
        "entity" | "score_holder" => _ = wrapper.passthrough(BYTE)?,
        "resource" | "resource_or_tag" | "resource_or_tag_key" | "resource_key" | "resource_selector" => _ = wrapper.passthrough(STRING)?,
        "time" => _ = wrapper.passthrough(INT)?, // The least time
        _ => {}
    }
    Ok(())
}

pub(crate) fn argument_26_4(wrapper: &mut Wrapper<'_>, name: &str) -> Result<(), Error> {
    match name {
        "double" => bounds!(wrapper, DOUBLE),
        "float" => bounds!(wrapper, FLOAT),
        "integer" | "time" => bounds!(wrapper, INT),
        "long" => bounds!(wrapper, LONG),
        "pattern" => {
            wrapper.passthrough(STRING)?;
            wrapper.passthrough(TRUSTED_OPTIONAL_TAG)?; // What the client says if it doesn't fit
        }
        "vec2" | "vec3" => _ = wrapper.passthrough(BOOLEAN)?, // To the middle of a block
        "loot_table" | "loot_predicate" | "loot_modifier" | "context_float_provider" | "context_int_provider" | "slot_source" => {
            wrapper.passthrough(VAR_INT)?; // In which context
        }
        _ => return argument_1_19_4(wrapper, name),
    }
    Ok(())
}
