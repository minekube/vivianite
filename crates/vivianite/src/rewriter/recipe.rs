//! What the recipe book shows
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_21_4to1_21_5/rewriter/RecipeDisplayRewriter1_21_5.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_2to26_3/rewriter/RecipeDisplayRewriter26_3.java

use super::Rules;
use super::item_packets::template;
use crate::item::components::TRIM_PATTERN;
use crate::protocol::Registry;
use crate::types::{BOOLEAN, BYTE, FLOAT, HOLDER_SET, HolderSet, OPTIONAL_VAR_INT, STRING, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};
use std::collections::HashSet;

/// How deep a slot can show slots. Java has no limit but its stack.
const MAX_DEPTH: u32 = 512;
const UNKNOWN: ErrorKind = ErrorKind::Malformed("a display of a slot");

/// What the classes of the versions have changed
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/RecipeDisplayRewriter.java
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Format {
    V1_21_2,
    /// The pattern of a trim is not a slot any more
    V1_21_5,
    /// Between the two
    V1_21_4To1_21_5,
    V1_21_5To1_21_4,
    /// A tag is a set of items
    V26_3,
}

struct Displays<'a, 'b, 'c> {
    rules: Rules,
    wrapper: &'a mut Wrapper<'b>,
    context: &'a mut Context<'c>,
}

pub(crate) fn register_update_recipes(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            wrapper.passthrough(STRING)?; // Group
            let items = wrapper.passthrough(VAR_INT_ARRAY_PRIMITIVE)?;
            items.iter_mut().for_each(|it| *it = new_item(rules, *it));
        }
        let mut displays = Displays { rules, wrapper, context };
        let mut inputs = Vec::new();
        for _ in 0..*displays.wrapper.passthrough(VAR_INT)? {
            // For the stonecutter. Its ids stay until all of them are known.
            inputs.push(displays.wrapper.passthrough_place(HOLDER_SET)?);
            displays.slot(0)?;
        }
        stonecutter_inputs(rules, displays.wrapper, &inputs)
    });
}

/// `rewriteStonecutterInputs`: an item that becomes the input of another recipe would show what the server doesn't make of it
fn stonecutter_inputs(rules: Rules, wrapper: &mut Wrapper<'_>, inputs: &[usize]) -> Result<(), Error> {
    let Some(items) = &rules.data().items else { return Ok(()) };
    let is_own = |id: i32, new: i32| items.back.as_ref().and_then(|it| it.get(new)) == Some(id);
    let mut own = HashSet::new();
    for &place in inputs {
        if let HolderSet::Ids(ids) = wrapper.at(HOLDER_SET, place)? {
            own.extend(ids.iter().map(|&it| (it, new_item(rules, it))).filter(|&(id, new)| is_own(id, new)).map(|it| it.1));
        }
    }
    let no_match = items.mapped_id("barrier");
    for &place in inputs {
        if let HolderSet::Ids(ids) = wrapper.at(HOLDER_SET, place)? {
            for id in ids {
                let new = new_item(rules, *id);
                *id = no_match.filter(|_| !is_own(*id, new) && own.contains(&new)).unwrap_or(new);
            }
        }
    }
    Ok(())
}

pub(crate) fn register_recipe_book_add(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let mut displays = Displays { rules, wrapper, context };
        for _ in 0..*displays.wrapper.passthrough(VAR_INT)? {
            displays.wrapper.passthrough(VAR_INT)?; // Id
            displays.recipe()?;
            displays.wrapper.passthrough(OPTIONAL_VAR_INT)?; // Group
            displays.wrapper.passthrough(VAR_INT)?; // Category
            if *displays.wrapper.passthrough(BOOLEAN)? {
                for _ in 0..*displays.wrapper.passthrough(VAR_INT)? {
                    ingredient(rules, displays.wrapper)?;
                }
            }
            displays.wrapper.passthrough(BYTE)?; // Flags
        }
        Ok(())
    });
}

pub(crate) fn register_place_ghost_recipe(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Container
        Displays { rules, wrapper, context }.recipe()
    });
}

/// Without a new id it keeps the old one
pub(crate) fn new_item(rules: Rules, id: i32) -> i32 {
    rules.data().items.as_ref().and_then(|it| it.ids.get(id)).unwrap_or(id)
}

impl Displays<'_, '_, '_> {
    fn recipe(&mut self) -> Result<(), Error> {
        match *self.wrapper.passthrough(VAR_INT)? {
            // Without a shape: ingredients, result, station
            0 => {
                self.list(0)?;
                self.slots(2, 0)
            }
            // With one
            1 => {
                self.wrapper.passthrough(VAR_INT)?; // Width
                self.wrapper.passthrough(VAR_INT)?; // Height
                self.list(0)?;
                self.slots(2, 0)
            }
            // Furnace: ingredient, fuel, result, station
            2 => {
                self.slots(4, 0)?;
                self.wrapper.passthrough(VAR_INT)?; // Duration
                self.wrapper.passthrough(FLOAT)?; // Experience
                Ok(())
            }
            // Stonecutter: input, result, station
            3 => self.slots(3, 0),
            // Smithing: template, base, addition, result, station
            4 => self.slots(5, 0),
            _ => Ok(()),
        }
    }

    fn slots(&mut self, count: usize, depth: u32) -> Result<(), Error> {
        (0..count).try_for_each(|_| self.slot(depth))
    }

    fn list(&mut self, depth: u32) -> Result<(), Error> {
        for _ in 0..*self.wrapper.passthrough(VAR_INT)? {
            self.slot(depth)?;
        }
        Ok(())
    }

    /// `handleSlotDisplay`
    fn slot(&mut self, depth: u32) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(ErrorKind::Limit("the depth of a recipe").into());
        }
        let displays = self.rules.data().slot_displays.as_ref().ok_or(UNKNOWN)?;
        let kind = self.wrapper.read(VAR_INT)?;
        let new = displays.ids.get(kind);
        let kind = displays.name(kind).ok_or(UNKNOWN)?;
        if self.rules.slot_display(self.wrapper, kind)? {
            return Ok(());
        }
        self.wrapper.write(VAR_INT, new.unwrap_or(0));
        if new.is_some() {
            return self.content(kind, depth + 1);
        }
        // What the client doesn't know is an empty slot
        let (rules, context) = (self.rules, &mut *self.context);
        self.wrapper.reads_only(|wrapper| Displays { rules, wrapper, context }.content(kind, depth + 1))
    }

    fn content(&mut self, kind: &str, depth: u32) -> Result<(), Error> {
        match kind {
            "with_any_potion" => self.slot(depth),
            "only_with_component" => {
                self.slot(depth)?;
                let id = self.wrapper.read(VAR_INT)?;
                let components = self.rules.data().data_components.as_ref().ok_or(UNKNOWN)?;
                self.wrapper.write(VAR_INT, components.ids.get(id).unwrap_or(0));
                Ok(())
            }
            "item" => {
                let id = self.wrapper.read(VAR_INT)?;
                self.wrapper.write(VAR_INT, new_item(self.rules, id));
                Ok(())
            }
            "item_stack" => template(self.rules, self.wrapper, self.context),
            "tag" => self.rules.recipe_tag(self.rules, self.wrapper),
            // Dye and target, or input and what is left of it
            "dyed" | "with_remainder" => self.slots(2, depth),
            // Base, material and pattern
            "smithing_trim" => {
                self.slots(2, depth)?;
                match self.rules.recipes() {
                    Format::V1_21_2 => return self.slot(depth),
                    Format::V1_21_5 | Format::V26_3 => drop(self.wrapper.passthrough(&TRIM_PATTERN)?),
                    Format::V1_21_4To1_21_5 => {
                        let (rules, context) = (self.rules, &mut *self.context);
                        self.wrapper.reads_only(|wrapper| Displays { rules, wrapper, context }.slot(depth))?;
                        // Java doesn't look whether it is in the pattern of another one
                        self.wrapper.writes_again();
                        self.wrapper.write(&TRIM_PATTERN, vec![1]); // The first one of the registry
                    }
                    Format::V1_21_5To1_21_4 => {
                        self.wrapper.read(&TRIM_PATTERN)?;
                        self.wrapper.write(VAR_INT, 0); // An empty slot
                    }
                }
                Ok(())
            }
            "composite" => self.list(depth),
            _ => Ok(()),
        }
    }
}

fn ingredient(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    if let HolderSet::Ids(ids) = wrapper.passthrough(HOLDER_SET)? {
        ids.iter_mut().for_each(|it| *it = new_item(rules, *it));
    }
    Ok(())
}

/// `handleTag`
pub(crate) fn tag(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    if rules.recipes() >= Format::V26_3 {
        return ingredient(rules, wrapper);
    }
    wrapper.passthrough(STRING)?; // Its name
    Ok(())
}
