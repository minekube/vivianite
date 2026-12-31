//! 1.21 wants all recipes at once, with what they are made of
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_2to1_21/storage/RecipeStorage.java

use crate::generated::v1_21_2_to_1_21::RULES;
use crate::item::Item;
use crate::java::{self, NULL};
use crate::packets::clientbound_play_1_21 as packets;
use crate::rewriter::item::to_client;
use crate::types::{
    BOOLEAN, BYTE, FLOAT, HOLDER_SET, HolderSet, OPTIONAL_VAR_INT, STRING, STRING_ARRAY, Type, VAR_INT, VAR_INT_ARRAY_PRIMITIVE, VarInt,
};
use crate::version_types::TYPES_1_21_2;
use crate::wrapper::ENCODED;
use crate::{Context, Error, ErrorKind, ProtocolVersion, Wrapper};
use std::collections::HashSet;

type Settings = [bool; 8];

/// Recipes as 1.21 gets them, without those for stone cutters in the order in which they came
#[derive(Default)]
pub(crate) struct Recipes {
    all: Vec<Recipe>,
    stone_cutter: Vec<Box<[u8]>>,
    settings: Settings,
}

struct Recipe {
    index: i32,
    is_highlighted: bool,
    /// All of it but the name
    bytes: Box<[u8]>,
}

/// Displays can be parts of displays
const MAX_DEPTH: u32 = 16;

struct Reading<'a, 'b, 'c> {
    wrapper: &'a mut Wrapper<'b>,
    context: &'a mut Context<'c>,
    depth: u32,
}

/// What has to be written before the name of the group is known
enum Kind {
    Shapeless,
    Shaped { width: i32, height: i32 },
    Furnace { duration: i32, experience: f32 },
}

impl Reading<'_, '_, '_> {
    /// `readRecipe`, `None` for those that 1.21 gets from somewhere else or not at all
    fn recipe(&mut self) -> Result<Option<Recipe>, Error> {
        let index = self.wrapper.read(VAR_INT)?;
        let recipe = match self.wrapper.read(VAR_INT)? {
            0 => {
                let ingredients = self.displays()?;
                let result = self.single()?;
                self.display()?; // Where it is made
                Some((Kind::Shapeless, ingredients, result))
            }
            1 => {
                let (width, height) = (self.wrapper.read(VAR_INT)?, self.wrapper.read(VAR_INT)?);
                let ingredients = self.displays()?;
                let result = self.single()?;
                self.display()?;
                Some((Kind::Shaped { width, height }, ingredients, result))
            }
            2 => {
                let ingredient = self.display()?;
                self.display()?; // Fuel
                let result = self.single()?;
                self.display()?;
                let duration = self.wrapper.read(VAR_INT)?;
                Some((Kind::Furnace { duration, experience: self.wrapper.read(FLOAT)? }, vec![ingredient], result))
            }
            it @ (3 | 4) => {
                for _ in 0..if it == 3 { 3 } else { 5 } {
                    self.display()?;
                }
                None
            }
            _ => None,
        };
        let group = self.wrapper.read(OPTIONAL_VAR_INT)?;
        let category = self.wrapper.read(VAR_INT)?;
        if self.wrapper.read(BOOLEAN)? {
            for _ in 0..self.wrapper.read(VAR_INT)? {
                self.wrapper.read(HOLDER_SET)?;
            }
        }
        let is_highlighted = self.wrapper.read(BYTE)? & 2 != 0;
        let Some((kind, ingredients, result)) = recipe else { return Ok(None) };

        let serializer = match (&kind, category) {
            (Kind::Shapeless, _) => 1,
            (Kind::Shaped { .. }, _) => 0,
            (_, 7 | 8) => 16, // A blast furnace
            (_, 9) => 17,     // A smoker
            (_, 12) => 18,    // A campfire
            _ => 15,
        };
        let mut bytes = Vec::new();
        VAR_INT.write(&mut bytes, &serializer)?;
        STRING.write(&mut bytes, &group.map_or_else(String::new, |it| it.to_string()))?;
        VAR_INT.write(&mut bytes, &category_of_book(category))?;
        match kind {
            Kind::Shapeless => VarInt::put_length(&mut bytes, ingredients.len())?,
            Kind::Shaped { width, height } => {
                VAR_INT.write(&mut bytes, &width)?;
                VAR_INT.write(&mut bytes, &height)?;
                if usize::try_from(width.wrapping_mul(height)) != Ok(ingredients.len()) {
                    return Err(ErrorKind::Malformed("a recipe").into());
                }
            }
            Kind::Furnace { .. } => {}
        }
        // Java writes them with the type of 1.21.2
        ingredients.iter().try_for_each(|it| TYPES_1_21_2.items.write(&mut bytes, it))?;
        TYPES_1_21_2.item.write(&mut bytes, &result)?;
        match kind {
            Kind::Shapeless => {}
            Kind::Shaped { .. } => BOOLEAN.write(&mut bytes, &false)?,
            Kind::Furnace { duration, experience } => {
                FLOAT.write(&mut bytes, &experience)?;
                VAR_INT.write(&mut bytes, &duration)?;
            }
        }
        Ok(Some(Recipe { index, is_highlighted, bytes: bytes.into() }))
    }

    /// `readStoneCutterRecipes`
    fn stone_cutter_recipe(&mut self) -> Result<Box<[u8]>, Error> {
        let ingredient = match self.wrapper.read(HOLDER_SET)? {
            HolderSet::Tag(_) => vec![Item::new(1, 1)],
            HolderSet::Ids(ids) => ids.into_iter().map(|it| Ok(Item::new(new_item_id(it)?, 1))).collect::<Result<_, Error>>()?,
        };
        let result = self.single()?;
        let mut bytes = Vec::new();
        VAR_INT.write(&mut bytes, &19)?;
        STRING.write(&mut bytes, &String::new())?;
        TYPES_1_21_2.items.write(&mut bytes, &ingredient)?;
        TYPES_1_21_2.item.write(&mut bytes, &result)?;
        Ok(bytes.into())
    }

    /// `readSingleSlotDisplay`
    fn single(&mut self) -> Result<Item, Error> {
        Ok(self.display()?.into_iter().next().unwrap_or_else(|| Item::new(1, 1)))
    }

    /// `readSlotDisplayList`
    fn displays(&mut self) -> Result<Vec<Vec<Item>>, Error> {
        let count = self.wrapper.read(VAR_INT)?;
        if count < 0 {
            return Err(ErrorKind::Malformed("a recipe").into());
        }
        (0..count).map(|_| self.display()).collect()
    }

    /// `readSlotDisplay`: the items that can be in a slot
    fn display(&mut self) -> Result<Vec<Item>, Error> {
        if self.depth >= MAX_DEPTH {
            return Err(ErrorKind::Malformed("a recipe").into());
        }
        self.depth += 1;
        let items = match self.wrapper.read(VAR_INT)? {
            2 => match self.wrapper.read(VAR_INT)? {
                0 => Vec::new(),
                id => vec![Item::new(new_item_id(id)?, 1)],
            },
            3 => {
                let mut item = self.wrapper.read(&TYPES_1_21_2.item)?;
                to_client(RULES, self.context, &mut item, false)?;
                if item.is_empty() { Vec::new() } else { vec![item] }
            }
            4 => {
                self.wrapper.read(STRING)?;
                Vec::new()
            }
            // Something with a trim, and something of which another thing is left
            it @ (5 | 6) => {
                for _ in 0..if it == 5 { 3 } else { 2 } {
                    self.display()?;
                }
                Vec::new()
            }
            7 => self.displays()?.into_iter().next().ok_or(NULL)?,
            _ => Vec::new(),
        };
        self.depth -= 1;
        Ok(items)
    }
}

/// `writeCategory`
fn category_of_book(category: i32) -> i32 {
    match category {
        4 | 9 | 12 => 0,     // Food
        0 | 5 | 7 | 10 => 1, // Blocks
        _ => 2,
    }
}

/// `BackwardsMappingData.getNewItemId`: -1 if there is none, which Java writes like that
fn new_item_id(id: i32) -> Result<i32, Error> {
    java::new_id(RULES.data().items.as_ref(), id)
}

/// They have no names anymore. With zeros in front they stay in this order.
fn identifier(index: i32) -> String {
    format!("{index:06}")
}

fn write_settings(wrapper: &mut Wrapper<'_>, settings: Settings) {
    settings.into_iter().for_each(|it| wrapper.write(BOOLEAN, it));
}

/// `sendRecipes`
fn send(context: &mut Context<'_>) -> Result<(), Error> {
    // The step to 1.12.2 throws them away, and none before it keeps anything of them, decision 153
    let gets_recipes = context.route().client() >= ProtocolVersion::V1_13;
    let recipes = context.storage::<Recipes>()?;
    let highest = recipes.all.iter().map(|it| it.index).max().unwrap_or(-1).max(-1);
    let of_stone_cutter = recipes.stone_cutter.iter().zip(1..).map(|(it, place)| (highest.wrapping_add(place), false, it));
    let mut all = recipes.all.iter().map(|it| (it.index, it.is_highlighted, &it.bytes)).chain(of_stone_cutter).collect::<Vec<_>>();
    all.sort_by_key(|it| it.0);

    let update = gets_recipes.then(|| {
        let mut update = Wrapper::new(packets::UPDATE_RECIPES);
        update.write(VAR_INT, i32::try_from(all.len()).unwrap_or(i32::MAX));
        for (index, _, bytes) in &all {
            update.write(STRING, identifier(*index));
            update.write(ENCODED, bytes.to_vec());
        }
        update
    });
    // The server only tells which ones are unlocked, so all of them are
    let mut unlocked = Wrapper::new(packets::RECIPE);
    unlocked.write(VAR_INT, 0);
    write_settings(&mut unlocked, recipes.settings);
    unlocked.write(STRING_ARRAY, all.iter().map(|it| identifier(it.0)).collect());
    unlocked.write(STRING_ARRAY, all.iter().filter(|it| it.1).map(|it| identifier(it.0)).collect());
    if let Some(update) = update {
        context.send(update)?;
    }
    context.send(unlocked)
}

// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 RECIPE_BOOK_ADD #d803a313
pub(crate) fn add(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut new = Vec::new();
    for _ in 0..wrapper.read(VAR_INT)? {
        new.extend(Reading { wrapper, context, depth: 0 }.recipe()?);
    }
    let recipes = context.storage::<Recipes>()?;
    if wrapper.read(BOOLEAN)? {
        recipes.all.clear();
    }
    recipes.all.append(&mut new);
    send(context)?;
    wrapper.cancel();
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 RECIPE_BOOK_REMOVE #bf0fa159
pub(crate) fn remove(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let ids = wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
    let recipes = context.storage::<Recipes>()?;
    let removed = ids.iter().copied().collect::<HashSet<_>>();
    recipes.all.retain(|it| !removed.contains(&it.index));
    wrapper.write(VAR_INT, 2);
    write_settings(wrapper, recipes.settings);
    wrapper.write(STRING_ARRAY, ids.into_iter().map(identifier).collect());
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 RECIPE_BOOK_SETTINGS #3f0b7bac
pub(crate) fn settings(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut settings = Settings::default();
    for it in &mut settings {
        *it = wrapper.read(BOOLEAN)?;
    }
    context.storage::<Recipes>()?.settings = settings;
    wrapper.cancel();
    Ok(())
}

/// What goes into a furnace is in the recipes of 1.21. Those for stone cutters wait for the next of the others.
// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 UPDATE_RECIPES #be889854
pub(crate) fn update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    for _ in 0..wrapper.read(VAR_INT)? {
        wrapper.read(STRING)?;
        wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
    }
    let mut new = Vec::new();
    for _ in 0..wrapper.read(VAR_INT)? {
        new.push(Reading { wrapper, context, depth: 0 }.stone_cutter_recipe()?);
    }
    context.storage::<Recipes>()?.stone_cutter = new;
    wrapper.cancel();
    Ok(())
}
