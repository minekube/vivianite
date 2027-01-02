//! 1.21.2 doesn't get the recipes anymore, just how those look that are in its book, and what goes into some blocks
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_21to1_21_2/rewriter/RecipeRewriter1_21_2.java

use crate::generated::v1_21_to_1_21_2::RULES;
use crate::item::Item;
use crate::java::{self, NULL};
use crate::key::strip_minecraft_namespace;
use crate::packets;
use crate::rewriter::item::to_client;
use crate::types::{
    BOOLEAN, BYTE, FLOAT, HOLDER_SET, HolderSet, OPTIONAL_VAR_INT, STRING, STRING_ARRAY, Type, VAR_INT, VAR_INT_ARRAY_PRIMITIVE, VarInt,
};
use crate::version_types::{TYPES_1_21, TYPES_1_21_2};
use crate::wrapper::ENCODED;
use crate::{Context, Error, ErrorKind, Wrapper};
use std::collections::HashSet;

/// All recipes that the server has sent.
///
/// Java keeps whole items, for thousands of recipes of each connection. Here they stay as they are written.
#[derive(Default)]
pub(crate) struct Recipes {
    all: Vec<Recipe>,
    /// Places in `all`
    by_key: java::Map<String, usize>,
    was_sent: bool,
}

struct Recipe {
    identifier: Box<str>,
    /// Not the place in `all` if two have the same name
    index: i32,
    shows_notification: bool,
    /// How it looks, with its kind first
    display: Box<[u8]>,
    /// Its group, category and ingredients, as they are in the book
    entry: Box<[u8]>,
}

/// The bytes of a recipe while it is read
struct Builder {
    display: Vec<u8>,
    group: i32,
    category: i32,
    ingredients: Vec<Vec<i32>>,
}

struct StoneCutterRecipe {
    ingredient: Vec<i32>,
    result: Item,
}

const SLOT_DISPLAY_EMPTY: i32 = 0;
const SLOT_DISPLAY_ANY_FUEL: i32 = 1;
const SLOT_DISPLAY_ITEM: i32 = 3;
const SLOT_DISPLAY_COMPOSITE: i32 = 7;

/// What is only needed while the packet with the recipes is read
#[derive(Default)]
struct Reading {
    recipes: Recipes,
    groups: java::Map<String, i32>,
    /// What can be put into a block, in the order of the first recipe for it
    inputs: Vec<(&'static str, Vec<i32>)>,
    stone_cutter: Vec<StoneCutterRecipe>,
}

impl Recipes {
    fn by_key(&self, key: &str) -> Option<&Recipe> {
        self.by_key.get(strip_minecraft_namespace(key)).and_then(|it| self.all.get(*it))
    }

    fn by_display(&self, id: i32) -> Option<&Recipe> {
        self.all.get(usize::try_from(id).ok()?)
    }
}

impl Builder {
    /// `writeRecipeDisplay` starts with this
    fn new(kind: i32, group: i32, category: i32) -> Result<Self, Error> {
        let mut it = Self { display: Vec::new(), group, category, ingredients: Vec::new() };
        it.number(kind)?;
        Ok(it)
    }

    fn number(&mut self, value: i32) -> Result<(), Error> {
        VAR_INT.write(&mut self.display, &value)
    }

    fn item(&mut self, item: &Item) -> Result<(), Error> {
        write_item_display(&mut self.display, item)
    }

    fn ingredient(&mut self, items: &[Item]) -> Result<(), Error> {
        match items {
            [] => self.number(SLOT_DISPLAY_EMPTY)?,
            [item] => self.item(item)?,
            _ => {
                self.number(SLOT_DISPLAY_COMPOSITE)?;
                VarInt::put_length(&mut self.display, items.len())?;
                items.iter().try_for_each(|it| self.item(it))?;
            }
        }
        // The client doesn't want to know of those that are empty
        if !items.is_empty() {
            self.ingredients.push(ids(items));
        }
        Ok(())
    }

    fn finish(self, identifier: &str, shows_notification: bool) -> Result<Recipe, Error> {
        let mut entry = Vec::new();
        OPTIONAL_VAR_INT.write(&mut entry, &Some(self.group).filter(|it| *it != -1))?;
        VAR_INT.write(&mut entry, &self.category)?;
        BOOLEAN.write(&mut entry, &true)?;
        VarInt::put_length(&mut entry, self.ingredients.len())?;
        self.ingredients.into_iter().try_for_each(|it| HOLDER_SET.write(&mut entry, &HolderSet::Ids(it)))?;
        Ok(Recipe { identifier: identifier.into(), index: 0, shows_notification, display: self.display.into(), entry: entry.into() })
    }
}

fn write_item_display(output: &mut Vec<u8>, item: &Item) -> Result<(), Error> {
    VAR_INT.write(output, &SLOT_DISPLAY_ITEM)?;
    TYPES_1_21_2.item.write(output, item)
}

fn length(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

fn ids(ingredient: &[Item]) -> Vec<i32> {
    ingredient.iter().map(|it| it.id).collect()
}

impl Reading {
    fn recipe(&mut self, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, identifier: &str, of_type: &str) -> Result<(), Error> {
        match of_type {
            "crafting_shapeless" => {
                let mut recipe = Builder::new(0, self.group(wrapper)?, wrapper.read(VAR_INT)?)?;
                let count = wrapper.read(VAR_INT)?;
                recipe.number(count)?;
                self.crafting(wrapper, context, recipe, count, |recipe, _| recipe.finish(identifier, true))
            }
            "crafting_shaped" => {
                let mut recipe = Builder::new(1, self.group(wrapper)?, wrapper.read(VAR_INT)?)?;
                let (width, height) = (wrapper.read(VAR_INT)?, wrapper.read(VAR_INT)?);
                let count = width.wrapping_mul(height);
                [width, height, count].into_iter().try_for_each(|it| recipe.number(it))?;
                self.crafting(wrapper, context, recipe, count, |recipe, wrapper| recipe.finish(identifier, wrapper.read(BOOLEAN)?))
            }
            "smelting" => self.smelting(wrapper, context, identifier, "furnace_input"),
            "blasting" => self.smelting(wrapper, context, identifier, "blast_furnace_input"),
            "smoking" => self.smelting(wrapper, context, identifier, "smoker_input"),
            "campfire_cooking" => self.smelting(wrapper, context, identifier, "campfire_input"),
            "stonecutting" => {
                self.group(wrapper)?;
                let ingredient = ids(&ingredient(wrapper, context)?);
                self.stone_cutter.push(StoneCutterRecipe { ingredient, result: item(wrapper, context)? });
                Ok(())
            }
            "smithing_transform" | "smithing_trim" => {
                for key in ["smithing_template", "smithing_base", "smithing_addition"] {
                    self.input(wrapper, context, key)?;
                }
                if of_type == "smithing_transform" {
                    wrapper.read(&TYPES_1_21.item)?;
                }
                Ok(())
            }
            // The client makes them up itself
            "crafting_decorated_pot"
            | "crafting_special_armordye"
            | "crafting_special_bookcloning"
            | "crafting_special_mapcloning"
            | "crafting_special_mapextending"
            | "crafting_special_firework_rocket"
            | "crafting_special_firework_star"
            | "crafting_special_firework_star_fade"
            | "crafting_special_tippedarrow"
            | "crafting_special_bannerduplicate"
            | "crafting_special_shielddecoration"
            | "crafting_special_shulkerboxcoloring"
            | "crafting_special_suspiciousstew"
            | "crafting_special_repairitem" => wrapper.read(VAR_INT).map(drop),
            // Has no category anymore
            "smithing" => Err(ErrorKind::NotPorted("a recipe for smithing before 1.19.4").into()),
            _ => Ok(()),
        }
    }

    /// `readRecipeGroup`
    fn group(&mut self, wrapper: &mut Wrapper<'_>) -> Result<i32, Error> {
        let name = wrapper.read(STRING)?;
        let name = strip_minecraft_namespace(&name);
        if name.is_empty() {
            return Ok(-1);
        }
        if let Some(known) = self.groups.get(name) {
            return Ok(*known);
        }
        let id = i32::try_from(self.groups.len()).unwrap_or(i32::MAX);
        self.groups.put(name.to_owned(), id)?;
        Ok(id)
    }

    /// `readRecipeInputs`
    fn input(&mut self, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, key: &'static str) -> Result<Vec<Item>, Error> {
        let ingredient = ingredient(wrapper, context)?;
        if !self.inputs.iter().any(|it| it.0 == key) {
            self.inputs.push((key, Vec::new()));
        }
        if let Some((_, known)) = self.inputs.iter_mut().find(|it| it.0 == key) {
            known.extend(ids(&ingredient));
        }
        Ok(ingredient)
    }

    fn smelting(&mut self, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, identifier: &str, key: &'static str) -> Result<(), Error> {
        let mut recipe = Builder::new(2, self.group(wrapper)?, wrapper.read(VAR_INT)?)?;
        recipe.ingredient(&self.input(wrapper, context, key)?)?;
        recipe.number(SLOT_DISPLAY_ANY_FUEL)?;
        recipe.item(&item(wrapper, context)?)?;
        recipe.number(SLOT_DISPLAY_EMPTY)?; // Where it is made
        let experience = wrapper.read(FLOAT)?;
        recipe.number(wrapper.read(VAR_INT)?)?;
        FLOAT.write(&mut recipe.display, &experience)?;
        self.put(recipe.finish(identifier, true)?)
    }

    fn crafting(
        &mut self,
        wrapper: &mut Wrapper<'_>,
        context: &mut Context<'_>,
        mut recipe: Builder,
        count: i32,
        finish: impl FnOnce(Builder, &mut Wrapper<'_>) -> Result<Recipe, Error>,
    ) -> Result<(), Error> {
        if count < 0 {
            return Err(ErrorKind::Malformed("a recipe").into());
        }
        for _ in 0..count {
            recipe.ingredient(&ingredient(wrapper, context)?)?;
        }
        recipe.item(&item(wrapper, context)?)?;
        recipe.number(SLOT_DISPLAY_EMPTY)?; // Where it is made
        self.put(finish(recipe, wrapper)?)
    }

    /// `addRecipe`
    fn put(&mut self, mut recipe: Recipe) -> Result<(), Error> {
        let recipes = &mut self.recipes;
        recipe.index = length(recipes.by_key.len());
        recipes.by_key.put(recipe.identifier.to_string(), recipes.all.len())?;
        recipes.all.push(recipe);
        Ok(())
    }

    /// `finalizeRecipes`: in the order of their names, blocks first
    fn sort(&mut self) -> Result<(), Error> {
        if self.stone_cutter.len() < 2 {
            return Ok(());
        }
        let data = RULES.data();
        let mut sorted = Vec::with_capacity(self.stone_cutter.len());
        for recipe in self.stone_cutter.drain(..) {
            let name = java::mapped_name_of(data.items.as_ref(), recipe.result.id)?.ok_or(NULL)?;
            let is_block = java::mapped_id_of(data.blocks.as_ref(), &name)? != -1;
            sorted.push((!is_block, name, recipe));
        }
        sorted.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        self.stone_cutter = sorted.into_iter().map(|it| it.2).collect();
        Ok(())
    }

    /// `writeUpdateRecipeInputs`
    fn write(&mut self, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
        wrapper.write(VAR_INT, length(self.inputs.len()));
        for (key, ids) in self.inputs.drain(..) {
            let mut known = HashSet::new();
            wrapper.write(STRING, key.to_owned());
            wrapper.write(VAR_INT_ARRAY_PRIMITIVE, ids.into_iter().filter(|it| known.insert(*it)).collect());
        }
        wrapper.write(VAR_INT, length(self.stone_cutter.len()));
        for StoneCutterRecipe { ingredient, result } in self.stone_cutter.drain(..) {
            wrapper.write(HOLDER_SET, HolderSet::Ids(ingredient));
            wrapper.write(VAR_INT, SLOT_DISPLAY_ITEM);
            wrapper.write(&TYPES_1_21_2.item, result);
        }
        Ok(())
    }
}

fn item(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<Item, Error> {
    let mut item = wrapper.read(&TYPES_1_21.item)?;
    to_client(RULES, context, &mut item, false)?;
    Ok(item)
}

/// `readIngredient`
fn ingredient(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<Vec<Item>, Error> {
    let mut items = wrapper.read(&TYPES_1_21.items)?;
    items.iter_mut().try_for_each(|it| to_client(RULES, context, it, false))?;
    Ok(items)
}

// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 UPDATE_RECIPES #8ea830b8
pub(crate) fn update_recipes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut reading = Reading::default();
    reading.recipes.was_sent = true;
    for _ in 0..wrapper.read(VAR_INT)? {
        let identifier = wrapper.read(STRING)?;
        let serializer = wrapper.read(VAR_INT)?;
        let of_type = java::name_of(RULES.data().recipe_serializers.as_ref(), serializer)?.ok_or(NULL)?;
        reading.recipe(wrapper, context, strip_minecraft_namespace(&identifier), strip_minecraft_namespace(&of_type))?;
    }
    reading.sort()?;
    reading.write(wrapper)?;
    *context.storage::<Recipes>()? = reading.recipes;
    Ok(())
}

/// `None` if the recipes aren't there yet, where Java fails
fn recipes<'a>(context: &'a mut Context<'_>) -> Result<Option<&'a Recipes>, Error> {
    Ok(Some(&*context.storage::<Recipes>()?).filter(|it| it.was_sent))
}

// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 RECIPE #74b92c6d
pub(crate) fn recipe(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const INIT: i32 = 0;
    const ADD: i32 = 1;
    const REMOVE: i32 = 2;
    const NOTIFICATION: i8 = 1;
    const HIGHLIGHT: i8 = 2;
    let state = *wrapper.passthrough(VAR_INT)?;
    let mut settings = Wrapper::new(packets::clientbound_play_1_21_2::RECIPE_BOOK_SETTINGS);
    for _ in 0..8 {
        settings.write(BOOLEAN, wrapper.read(BOOLEAN)?);
    }
    context.send(settings)?;

    let keys = wrapper.read(STRING_ARRAY)?;
    let mut highlighted = HashSet::new();
    if state == INIT {
        for it in wrapper.read(STRING_ARRAY)? {
            if !highlighted.insert(it) {
                return Err(ErrorKind::Malformed("a recipe twice").into());
            }
        }
    }
    let Some(recipes) = recipes(context)? else {
        wrapper.cancel();
        return Ok(());
    };
    wrapper.clear_input();
    wrapper.clear();

    if state == REMOVE {
        wrapper.set_packet_type(packets::clientbound_play_1_21_2::RECIPE_BOOK_REMOVE);
        match keys.iter().map(|it| recipes.by_key(it).map(|it| it.index)).collect::<Option<Vec<_>>>() {
            Some(ids) => wrapper.write(VAR_INT_ARRAY_PRIMITIVE, ids),
            None => wrapper.cancel(),
        }
        return Ok(());
    }

    // Those for stone cutters and smiths aren't there
    let known = keys.iter().filter_map(|it| Some((it, recipes.by_key(it)?))).collect::<Vec<_>>();
    wrapper.write(VAR_INT, length(known.len()));
    for (key, recipe) in known {
        wrapper.write(VAR_INT, recipe.index);
        wrapper.write(ENCODED, recipe.display.to_vec());
        wrapper.write(ENCODED, recipe.entry.to_vec());
        let flags = match state {
            ADD if !recipe.shows_notification => HIGHLIGHT,
            ADD => NOTIFICATION | HIGHLIGHT,
            _ if highlighted.contains(key) => HIGHLIGHT,
            _ => 0,
        };
        wrapper.write(BYTE, flags);
    }
    wrapper.write(BOOLEAN, state == INIT); // Instead of those that the client has
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 PLACE_GHOST_RECIPE #cb3f0a2d
pub(crate) fn place_ghost_recipe(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let container = wrapper.read(BYTE)?;
    wrapper.write(VAR_INT, i32::from(container));
    let key = wrapper.read(STRING)?;
    match recipes(context)?.ok_or(NULL)?.by_key(&key) {
        Some(recipe) => {
            wrapper.write(ENCODED, recipe.display.to_vec());
        }
        None => wrapper.cancel(),
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.convertServerboundRecipeDisplayId/1 #f9322638
pub(crate) fn display_id_to_key(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let id = wrapper.read(VAR_INT)?;
    match recipes(context)?.ok_or(NULL)?.by_display(id) {
        Some(recipe) => wrapper.write(STRING, recipe.identifier.to_string()),
        None => wrapper.cancel(),
    }
    Ok(())
}
