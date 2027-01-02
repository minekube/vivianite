//! All components, each in every format that it has had.
//!
//! Defaults are the bytes that Java would write for them: a field that has its default isn't part of the hash.

use super::hash::{armor_materials, fish_pattern, modifier_display, pot_sides, tag_name};
use super::rewrite::{Missing, Rewriting, Role};
use super::shape::Shape::{
    Array, Bool, Choice, Double, Either, Float, Hashed, Holder, HolderSet, Id, If, Int, LateKey, Levels, List, Nothing, NumberMap,
    Optional, Position, Record, Rewritten, Set, Text, TextMap, UnsignedByte, Uuid, VarInt, Words,
};
use super::shape::{
    Copying, Enum, Field, Nbt, Otherwise, Registry, Rewrite, Shape, When, always, inlined, not, present, read_length, unhashed,
};
use super::{Component, Content, ItemFormat, Items, ShapeType};
use crate::rewriter::{full_name, text};
use crate::types::{Type, VAR_INT};
use crate::{Error, ErrorKind, Input};
use vivianite_nbt::{Compound, List as NbtList, Tag};

const ANY: usize = usize::MAX;
const NO: &[u8] = &[0];
const YES: &[u8] = &[1];
const NONE: &[u8] = &[0];
const EMPTY_COMPOUND: &[u8] = &[10, 0];
const F0: &[u8] = &0_f32.to_be_bytes();
const F1: &[u8] = &1_f32.to_be_bytes();

const fn field(shape: &'static Shape) -> Component {
    Component { name: "", content: Content::Value(shape), is_rewritable: false, is_hashable: true }
}

const fn items(items: Items) -> Component {
    Component { name: "", content: Content::Items(items), is_rewritable: false, is_hashable: true }
}

macro_rules! components {
    ($($(#[$doc:meta])* $constant:ident $name:literal: $component:expr;)*) => {
        $($(#[$doc])* pub(crate) static $constant: Component = Component { name: $name, ..$component };)*
        /// All of them, for the tests
        #[cfg(test)]
        static ALL: &[&Component] = &[$(&$constant),*];
    };
}

/// Something that a step changes
const fn changes(shape: &'static Shape) -> Component {
    Component { is_rewritable: true, ..field(shape) }
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/EnumTypes.java
const fn names(names: &'static [&'static str]) -> Enum {
    Enum { names, otherwise: Otherwise::First }
}

const fn clamped(names: &'static [&'static str]) -> Enum {
    Enum { names, otherwise: Otherwise::Clamp }
}

const fn strict(names: &'static [&'static str]) -> Enum {
    Enum { names, otherwise: Otherwise::Fails }
}

static DYE_COLORS: Enum = names(&[
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
]);
static RARITIES: Enum = names(&["common", "uncommon", "rare", "epic"]);
static FOXES: Enum = names(&["red", "snow"]);
static SALMONS: Enum = clamped(&["small", "medium", "large"]);
static PARROTS: Enum = clamped(&["red_blue", "blue", "green", "yellow_blue", "gray"]);
static MOOSHROOMS: Enum = clamped(&["red", "brown"]);
static HORSES: Enum = Enum { names: &["white", "creamy", "chestnut", "brown", "black", "gray", "dark_brown"], otherwise: Otherwise::Wrap };
static LLAMAS: Enum = clamped(&["creamy", "white", "brown", "gray"]);
static AXOLOTLS: Enum = names(&["lucy", "wild", "gold", "cyan", "blue"]);
static RABBITS: Enum =
    Enum { names: &["brown", "white", "black", "white_splotched", "gold", "salt"], otherwise: Otherwise::Extra(99, "evil") };
static EQUIPMENT_SLOTS: Enum = names(&["mainhand", "feet", "legs", "chest", "head", "offhand", "body", "saddle"]);
static SWINGS: Enum = names(&["none", "whack", "stab"]);
static USE_ANIMATIONS: Enum =
    names(&["none", "eat", "drink", "block", "bow", "trident", "crossbow", "spyglass", "toot_horn", "brush", "bundle", "spear"]);
static USE_ANIMATIONS1_21_5: Enum =
    names(&["none", "eat", "drink", "block", "bow", "spear", "crossbow", "spyglass", "toot_horn", "brush", "bundle"]);
static VILLAGERS: Enum = strict(&["desert", "jungle", "plains", "savanna", "snow", "swamp", "taiga"]);
pub(crate) static POTIONS: Enum = strict(&[
    "water",
    "mundane",
    "thick",
    "awkward",
    "night_vision",
    "long_night_vision",
    "invisibility",
    "long_invisibility",
    "leaping",
    "long_leaping",
    "strong_leaping",
    "fire_resistance",
    "long_fire_resistance",
    "swiftness",
    "long_swiftness",
    "strong_swiftness",
    "slowness",
    "long_slowness",
    "strong_slowness",
    "turtle_master",
    "long_turtle_master",
    "strong_turtle_master",
    "water_breathing",
    "long_water_breathing",
    "healing",
    "strong_healing",
    "harming",
    "strong_harming",
    "poison",
    "long_poison",
    "strong_poison",
    "regeneration",
    "long_regeneration",
    "strong_regeneration",
    "strength",
    "long_strength",
    "strong_strength",
    "weakness",
    "long_weakness",
    "luck",
    "slow_falling",
    "long_slow_falling",
    "wind_charged",
    "weaving",
    "oozing",
    "infested",
    "freezing",
    "long_freezing",
]);
pub(crate) static MOB_EFFECTS: Enum = strict(&[
    "speed",
    "slowness",
    "haste",
    "mining_fatigue",
    "strength",
    "instant_health",
    "instant_damage",
    "jump_boost",
    "nausea",
    "regeneration",
    "resistance",
    "fire_resistance",
    "water_breathing",
    "invisibility",
    "blindness",
    "night_vision",
    "hunger",
    "weakness",
    "poison",
    "wither",
    "health_boost",
    "absorption",
    "saturation",
    "glowing",
    "levitation",
    "luck",
    "unluck",
    "slow_falling",
    "conduit_power",
    "dolphins_grace",
    "bad_omen",
    "hero_of_the_village",
    "darkness",
    "trial_omen",
    "raid_omen",
    "wind_charged",
    "weaving",
    "oozing",
    "infested",
    "breath_of_the_nautilus",
    "freezing",
]);
static CONSUME_EFFECTS: Enum = strict(&["apply_effects", "remove_effects", "clear_all_effects", "teleport_randomly", "play_sound"]);
static SLOT_GROUPS: Enum = strict(&["any", "mainhand", "offhand", "hand", "feet", "legs", "chest", "head", "armor", "body", "saddle"]);
static OPERATIONS: Enum = strict(&["add_value", "add_multiplied_base", "add_multiplied_total"]);
pub(super) static DISPLAY_TYPES: Enum = strict(&["default", "hidden", "override"]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FireworkExplosion.java
static EXPLOSIONS: Enum = strict(&["small_ball", "large_ball", "star", "creeper", "burst"]);

static DYE_COLOR: Shape = Shape::Enum(&DYE_COLORS);
static KEY: Shape = Shape::Key;
static TAG: Shape = Shape::Nbt(Nbt::Any);
pub(crate) static COMPOUND: Shape = Shape::Nbt(Nbt::Compound);
static TEXT_COMPONENT: Shape = Shape::Nbt(Nbt::Text);
/// One that Java copies before it changes it, where it fails if there is none
static GIVEN_TEXT: Shape = Rewritten(Rewrite::GivenText, &TEXT_COMPONENT);
static OPTIONAL_TEXT: Shape = Optional(&Text);
static OPTIONAL_KEY: Shape = Optional(&LateKey);
static INTS: Shape = List { of: &Int, max: ANY };
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/TagKeyType.java
static TAG_NAME: Shape = Hashed(&KEY, tag_name);
/// Only looked at when it is hashed
static LATE_TAG_NAME: Shape = Hashed(&LateKey, tag_name);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/SynchronizedRegistryEitherType.java
static CHICKEN_BY_NAME: Shape = Either(&Id(Registry::Synced("chicken_variant")), &LateKey);
static DAMAGE_TYPE_BY_NAME: Shape = Either(&Id(Registry::Synced("damage_type")), &LateKey);
static ZOMBIE_NAUTILUS_BY_NAME: Shape = Either(&Id(Registry::Synced("zombie_nautilus_variant")), &LateKey);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/SoundEventType.java
static SOUND_ITSELF: Shape = Record(&[always("sound_id", &LateKey), present("range", &Optional(&Float))]);
static SOUND_HOLDER: Shape = Holder { of: &SOUND_ITSELF, registry: Registry::Sounds };
/// A sound that is replaced if there is no new id
static SOUND: Shape = Rewritten(Rewrite::Sound(Missing::Unknown), &SOUND_HOLDER);
/// The same, or none
static KEPT_SOUND: Shape = Rewritten(Rewrite::Sound(Missing::Unknown), &Optional(&SOUND_HOLDER));
/// A sound that is left out if there is no new id
static OPTIONAL_SOUND: Shape = Rewritten(Rewrite::Sound(Missing::Nothing), &Optional(&SOUND_HOLDER));

static DAMAGE_TYPES: Shape = HolderSet(Registry::Synced("damage_type"));

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/UseEffects.java
static USE_EFFECTS_SHAPE: Shape = Record(&[
    not("can_sprint", &Bool, NO),
    not("interact_vibrations", &Bool, YES),
    not("speed_multiplier", &Float, &0.2_f32.to_be_bytes()),
]);

pub(super) static BLOCKS_OF_PREDICATE: Shape = Optional(&Rewritten(Rewrite::Ids(Role::Block), &HolderSet(Registry::Blocks)));
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BlockPredicate.java
pub(super) static OPTIONAL_COMPOUND: Shape = Optional(&COMPOUND);
pub(super) static STATE_MATCHERS: Shape = Optional(&List { of: &STATE_MATCHER, max: ANY });
static BLOCK_PREDICATE: Shape = Rewritten(
    Rewrite::BlockPredicate,
    &Record(&[unhashed(&BLOCKS_OF_PREDICATE), unhashed(&STATE_MATCHERS), unhashed(&OPTIONAL_COMPOUND), unhashed(&COMPONENT_MATCHERS)]),
);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/StatePropertyMatcher.java
static STATE_MATCHER: Shape =
    Record(&[unhashed(&Text), unhashed(&Either(&Text, &Record(&[unhashed(&OPTIONAL_TEXT), unhashed(&OPTIONAL_TEXT)])))]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/data/predicate/DataComponentMatchers.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/data/predicate/DataComponentPredicate.java
static COMPONENT_MATCHERS: Shape = Record(&[
    unhashed(&Shape::Components),
    unhashed(&List { of: &Record(&[unhashed(&Bool), unhashed(&VarInt), unhashed(&TAG)]), max: 64 }),
]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/AdventureModePredicate.java
static BLOCK_PREDICATES: Shape = List { of: &BLOCK_PREDICATE, max: ANY };
const ADVENTURE: Component = Component { is_hashable: false, ..changes(&BLOCK_PREDICATES) };

/// Before 1.21.11 there are no predicates that only ask whether a component is there
pub(super) static COMPONENT_MATCHERS1_21_5: Shape =
    Record(&[unhashed(&Shape::Components), unhashed(&List { of: &Record(&[unhashed(&VarInt), unhashed(&TAG)]), max: 64 })]);
static BLOCK_PREDICATE1_21_5: Shape = Rewritten(
    Rewrite::BlockPredicate,
    &Record(&[
        unhashed(&BLOCKS_OF_PREDICATE),
        unhashed(&STATE_MATCHERS),
        unhashed(&OPTIONAL_COMPOUND),
        unhashed(&COMPONENT_MATCHERS1_21_5),
    ]),
);
/// The bytes of one component as the same one of another version is written
pub(crate) fn move_value(from: &Component, to: &Component, bytes: Vec<u8>, components: &super::Components) -> Result<Vec<u8>, Error> {
    let is = |it: &Component, shape| matches!(it.content, Content::Value(it) if std::ptr::eq(it, shape));
    match (is(from, &BLOCK_PREDICATES), is(to, &BLOCK_PREDICATES)) {
        (false, true) if is(from, &BLOCK_PREDICATES1_21_5) => move_predicates(&bytes, components, true),
        (true, false) if is(to, &BLOCK_PREDICATES1_21_5) => move_predicates(&bytes, components, false),
        _ => Ok(bytes),
    }
}

/// Copies what somebody eats or is saved by, whose last field are effects. `change` gets those that teleport with their place and the bytes
/// of their value.
pub(crate) fn change_teleports(of: &Component, bytes: &[u8], mut change: impl FnMut(i32, &[u8], &mut Vec<u8>)) -> Result<Vec<u8>, Error> {
    const TELEPORT_RANDOMLY: i32 = 3;
    let Content::Value(Record([before @ .., effects])) = &of.content else { return Err(NO_EFFECTS.into()) };
    let List { of: Choice { shapes, .. }, .. } = effects.shape else { return Err(NO_EFFECTS.into()) };
    let components = super::Components::default();
    let copying = Copying { components: &components, rewriting: None, texts: None, context: None };
    let input = &mut Input::new(bytes, Input::CLIENTBOUND_DEPTH);
    let mut output = Vec::with_capacity(bytes.len() + 4);
    before.iter().try_for_each(|it| it.shape.copy(input, &mut output, &copying))?;
    let count = VAR_INT.read(input)?;
    VAR_INT.write(&mut output, &count)?;
    for place in 0..count {
        let id = VAR_INT.read(input)?;
        VAR_INT.write(&mut output, &id)?;
        let shape = super::shape::choose(shapes, id)?;
        if id != TELEPORT_RANDOMLY {
            shape.copy(input, &mut output, &copying)?;
            continue;
        }
        let mut value = Vec::with_capacity(5);
        shape.copy(input, &mut value, &copying)?;
        change(place, &value, &mut output);
    }
    Ok(output)
}

const NO_EFFECTS: ErrorKind = ErrorKind::Malformed("effects of a component");

/// The predicates of 1.21.5 for 1.21.11, or the other way round. Which of them only ask whether a component is there is forgotten then.
fn move_predicates(bytes: &[u8], components: &super::Components, is_newer: bool) -> Result<Vec<u8>, Error> {
    let copying = Copying { components, rewriting: None, texts: None, context: None };
    let input = &mut Input::new(bytes, Input::CLIENTBOUND_DEPTH);
    let mut output = Vec::with_capacity(bytes.len() + 4);
    let count = read_length(input, ANY)?;
    crate::types::VarInt::put_length(&mut output, count)?;
    for _ in 0..count {
        for shape in [&BLOCKS_OF_PREDICATE, &STATE_MATCHERS, &OPTIONAL_COMPOUND, &Shape::Components] {
            shape.copy(input, &mut output, &copying)?;
        }
        let count = read_length(input, 64)?;
        crate::types::VarInt::put_length(&mut output, count)?;
        for _ in 0..count {
            if is_newer {
                output.push(1);
            } else {
                input.i8()?;
            }
            Shape::VarInt.copy(input, &mut output, &copying)?;
            TAG.copy(input, &mut output, &copying)?;
        }
    }
    Ok(output)
}
static BLOCK_PREDICATES1_21_5: Shape = List { of: &BLOCK_PREDICATE1_21_5, max: ANY };
const ADVENTURE1_21_5: Component = Component { is_hashable: false, ..changes(&BLOCK_PREDICATES1_21_5) };
static BLOCK_PREDICATE1_20_5: Shape = Record(&[unhashed(&BLOCKS_OF_PREDICATE), unhashed(&STATE_MATCHERS), unhashed(&OPTIONAL_COMPOUND)]);
static ADVENTURE1_20_5_SHAPE: Shape = Record(&[unhashed(&List { of: &BLOCK_PREDICATE1_20_5, max: ANY }), IN_TOOLTIP]);
const ADVENTURE1_20_5: Component = Component { is_hashable: false, ..changes(&ADVENTURE1_20_5_SHAPE) };

/// Whether the tooltip shows it, which each component says for itself before 1.21.5
const IN_TOOLTIP: Field = unhashed(&Bool);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/AttributeModifiers1_20_5.java
static ATTRIBUTE_MODIFIERS1_20_5_SHAPE: Shape = Record(&[
    unhashed(&Rewritten(
        Rewrite::Entries(Role::Attribute),
        &List {
            of: &Record(&[
                unhashed(&Id(Registry::Attributes)),
                unhashed(&Uuid),
                unhashed(&Text),
                unhashed(&Double),
                unhashed(&VarInt),
                unhashed(&VarInt),
            ]),
            max: ANY,
        },
    )),
    IN_TOOLTIP,
]);
static ATTRIBUTE_MODIFIERS1_21_SHAPE: Shape = Rewritten(
    Rewrite::Entries(Role::Attribute),
    &List {
        of: &Record(&[
            always("type", &Id(Registry::Attributes)),
            always("id", &LateKey),
            always("amount", &Double),
            always("operation", &Shape::Enum(&OPERATIONS)),
            not("slot", &Shape::Enum(&SLOT_GROUPS), &[0]),
        ]),
        max: ANY,
    },
);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/AttributeModifiers1_21.java
static ATTRIBUTE_MODIFIERS_SHAPE: Shape = Rewritten(
    Rewrite::Texts,
    &Rewritten(
        Rewrite::Entries(Role::Attribute),
        &List {
            of: &Record(&[
                always("type", &Id(Registry::Attributes)),
                always("id", &LateKey),
                always("amount", &Double),
                always("operation", &Shape::Enum(&OPERATIONS)),
                not("slot", &Shape::Enum(&SLOT_GROUPS), &[0]),
                not("display", &Hashed(&If { id: 2, of: &GIVEN_TEXT }, modifier_display), &[0]),
            ]),
            max: ANY,
        },
    ),
);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/CustomModelData1_21_4.java
static CUSTOM_MODEL_DATA_SHAPE: Shape = Record(&[
    not("floats", &List { of: &Float, max: ANY }, NONE),
    not("flags", &List { of: &Bool, max: ANY }, NONE),
    not("strings", &List { of: &Text, max: ANY }, NONE),
    not("colors", &INTS, NONE),
]);

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/TooltipDisplay.java
const HIDDEN_COMPONENTS: Field =
    not("hidden_components", &Rewritten(Rewrite::HiddenComponents, &Set { of: &Id(Registry::DataComponents), max: 256 }), NONE);
static TOOLTIP_DISPLAY1_21_5_SHAPE: Shape = Record(&[not("hide_tooltip", &Bool, NO), HIDDEN_COMPONENTS]);
static TOOLTIP_DISPLAY26_4_SHAPE: Shape = Record(&[not("split_lines", &Bool, YES), not("hide_tooltip", &Bool, NO), HIDDEN_COMPONENTS]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FoodProperties1_21_2.java
static FOOD_SHAPE: Shape = Record(&[always("nutrition", &VarInt), always("saturation", &Float), not("can_always_eat", &Bool, NO)]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FoodProperties1_20_5.java
static FOOD_EFFECTS: Shape =
    List { of: &Record(&[unhashed(&Record(&[unhashed(&MOB_EFFECT), unhashed(&POTION_EFFECT_DATA)])), unhashed(&Float)]), max: ANY };
static FOOD1_20_5_SHAPE: Shape = Record(&[unhashed(&VarInt), unhashed(&Float), unhashed(&Bool), unhashed(&Float), unhashed(&FOOD_EFFECTS)]);
static FOOD1_21_SHAPE: Shape = Record(&[
    unhashed(&VarInt),
    unhashed(&Float),
    unhashed(&Bool),
    unhashed(&Float),
    unhashed(&Shape::Item(ItemFormat::OptionalFull)),
    unhashed(&FOOD_EFFECTS),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotionEffect.java
static POTION_EFFECTS: Shape = Rewritten(
    Rewrite::Entries(Role::MobEffect),
    &List { of: &Record(&[always("id", &MOB_EFFECT), inlined(&POTION_EFFECT_DATA)]), max: ANY },
);
static MOB_EFFECT: Shape = Id(Registry::MobEffects);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotionEffectData.java
static POTION_EFFECT_DATA: Shape = Record(&[
    Field { name: Some("amplifier"), shape: &UnsignedByte, when: When::NotZero },
    not("duration", &VarInt, &[0]),
    not("ambient", &Bool, NO),
    not("show_particles", &Bool, YES),
    always("show_icon", &Bool),
    present("hidden_effect", &Optional(&Shape::Nested(&POTION_EFFECT_DATA))),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/consumable/ConsumeEffect.java
static STATUS_EFFECTS: Shape = Record(&[always("effects", &POTION_EFFECTS), not("probability", &Float, F1)]);
static REMOVED_EFFECTS: Shape = Record(&[always("effects", &Rewritten(Rewrite::Ids(Role::MobEffect), &HolderSet(Registry::MobEffects)))]);
static PLAYED_SOUND: Shape = Record(&[always("sound", &SOUND)]);
const DIAMETER: Field = not("diameter", &Float, &16_f32.to_be_bytes());
static CONSUME_EFFECTS1_21_2: Shape = List {
    of: &Choice { names: &CONSUME_EFFECTS, shapes: &[&STATUS_EFFECTS, &REMOVED_EFFECTS, &Nothing, &Record(&[DIAMETER]), &PLAYED_SOUND] },
    max: ANY,
};
static CONSUME_EFFECTS26_3: Shape = List {
    of: &Choice {
        names: &CONSUME_EFFECTS,
        shapes: &[
            &STATUS_EFFECTS,
            &REMOVED_EFFECTS,
            &Nothing,
            &Record(&[DIAMETER, not("directional_particles", &Bool, YES)]),
            &PLAYED_SOUND,
        ],
    },
    max: ANY,
};
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/consumable/Consumable1_21_2.java
static CONSUMABLE1_21_2_SHAPE: Shape = Record(&[
    not("consume_seconds", &Float, &1.6_f32.to_be_bytes()),
    not("animation", &Shape::Enum(&USE_ANIMATIONS), &[1]),
    Field { name: Some("sound"), shape: &SOUND, when: When::NotSound("entity.generic.eat") },
    not("has_consume_particles", &Bool, YES),
    not("on_consume_effects", &CONSUME_EFFECTS1_21_2, NONE),
]);
static CONSUMABLE1_21_5_SHAPE: Shape = Record(&[
    not("consume_seconds", &Float, &1.6_f32.to_be_bytes()),
    not("animation", &Shape::Enum(&USE_ANIMATIONS1_21_5), &[1]),
    Field { name: Some("sound"), shape: &SOUND, when: When::NotSound("entity.generic.eat") },
    not("has_consume_particles", &Bool, YES),
    not("on_consume_effects", &CONSUME_EFFECTS1_21_2, NONE),
]);
static CONSUMABLE26_3_SHAPE: Shape = Record(&[
    not("consume_seconds", &Float, &1.6_f32.to_be_bytes()),
    not("animation", &Shape::Enum(&USE_ANIMATIONS), &[1]),
    Field { name: Some("sound"), shape: &SOUND, when: When::NotSound("entity.generic.eat") },
    not("has_consume_particles", &Bool, YES),
    not("on_consume_effects", &CONSUME_EFFECTS26_3, NONE),
]);
static CONSUMABLE26_4_SHAPE: Shape = Record(&[
    not("consume_seconds", &Float, &1.6_f32.to_be_bytes()),
    not("animation", &Shape::Enum(&USE_ANIMATIONS), &[1]),
    present("sound", &KEPT_SOUND),
    not("has_consume_particles", &Bool, YES),
    not("on_consume_effects", &CONSUME_EFFECTS26_3, NONE),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/UseCooldown.java
static USE_COOLDOWN_SHAPE: Shape =
    Record(&[always("seconds", &Float), present("cooldown_group", &Rewritten(Rewrite::OptionalItemName, &OPTIONAL_KEY))]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/ToolRule.java
static TOOL_RULE: Shape = Record(&[
    always("blocks", &Rewritten(Rewrite::Ids(Role::Block), &HolderSet(Registry::Blocks))),
    present("speed", &Optional(&Float)),
    present("correct_for_drops", &Optional(&Bool)),
]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/ToolProperties.java
static TOOL1_20_5_SHAPE: Shape = Record(&[unhashed(&List { of: &TOOL_RULE, max: ANY }), unhashed(&Float), unhashed(&VarInt)]);
static TOOL_SHAPE: Shape = Record(&[
    always("rules", &List { of: &TOOL_RULE, max: ANY }),
    not("default_mining_speed", &Float, F1),
    not("damage_per_block", &VarInt, &[1]),
    not("can_destroy_blocks_in_creative", &Bool, YES),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Weapon.java
static WEAPON_SHAPE: Shape = Record(&[not("item_damage_per_attack", &VarInt, &[1]), not("disable_blocking_for_seconds", &Float, F0)]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/AttackRange.java
static ATTACK_RANGE_SHAPE: Shape = Record(&[
    not("min_reach", &Float, F0),
    not("max_reach", &Float, &3_f32.to_be_bytes()),
    not("min_creative_reach", &Float, F0),
    not("max_creative_reach", &Float, &5_f32.to_be_bytes()),
    not("hitbox_margin", &Float, &0.3_f32.to_be_bytes()),
    not("mob_factor", &Float, F1),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Equippable.java
static ALLOWED_ENTITIES: Shape = Optional(&Rewritten(Rewrite::Ids(Role::Entity), &HolderSet(Registry::Entities)));
static EQUIPPABLE1_21_2_SHAPE: Shape = Record(&[
    unhashed(&VarInt),
    unhashed(&SOUND),
    unhashed(&OPTIONAL_TEXT),
    unhashed(&OPTIONAL_TEXT),
    unhashed(&ALLOWED_ENTITIES),
    unhashed(&Bool),
    unhashed(&Bool),
    unhashed(&Bool),
]);
static EQUIPPABLE1_21_5_SHAPE: Shape = Record(&[
    always("slot", &Shape::Enum(&EQUIPMENT_SLOTS)),
    Field { name: Some("equip_sound"), shape: &SOUND, when: When::NotSound("item.armor.equip_generic") },
    present("asset_id", &OPTIONAL_KEY),
    present("camera_overlay", &OPTIONAL_KEY),
    present("allowed_entities", &ALLOWED_ENTITIES),
    not("dispensable", &Bool, YES),
    not("swappable", &Bool, YES),
    not("damage_on_hurt", &Bool, YES),
    not("equip_on_interact", &Bool, NO),
]);
static EQUIPPABLE1_21_6_SHAPE: Shape = Record(&[
    always("slot", &Shape::Enum(&EQUIPMENT_SLOTS)),
    Field { name: Some("equip_sound"), shape: &SOUND, when: When::NotSound("item.armor.equip_generic") },
    present("asset_id", &OPTIONAL_KEY),
    present("camera_overlay", &OPTIONAL_KEY),
    present("allowed_entities", &ALLOWED_ENTITIES),
    not("dispensable", &Bool, YES),
    not("swappable", &Bool, YES),
    not("damage_on_hurt", &Bool, YES),
    not("equip_on_interact", &Bool, NO),
    not("can_be_sheared", &Bool, NO),
    Field { name: Some("shearing_sound"), shape: &SOUND, when: When::NotSound("item.shears.snip") },
]);
static EQUIPPABLE26_4_SHAPE: Shape = Record(&[
    always("slot", &Shape::Enum(&EQUIPMENT_SLOTS)),
    present("equip_sound", &KEPT_SOUND),
    present("asset_id", &OPTIONAL_KEY),
    present("camera_overlay", &OPTIONAL_KEY),
    present("allowed_entities", &ALLOWED_ENTITIES),
    not("dispensable", &Bool, YES),
    not("swappable", &Bool, YES),
    not("damage_on_hurt", &Bool, YES),
    not("equip_on_interact", &Bool, NO),
    not("can_be_sheared", &Bool, NO),
    present("shearing_sound", &KEPT_SOUND),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BlocksAttacks.java
const BLOCK_DELAY: Field = not("block_delay_seconds", &Float, F0);
const DISABLED_TIME: Field = not("disable_cooldown_scale", &Float, F1);
static DAMAGE_REDUCTIONS_SHAPE: Shape = List {
    of: &Record(&[
        not("horizontal_blocking_angle", &Float, &90_f32.to_be_bytes()),
        present("type", &Optional(&DAMAGE_TYPES)),
        always("base", &Float),
        always("factor", &Float),
    ]),
    max: ANY,
};
const DAMAGE_REDUCTIONS: Field = not(
    "damage_reductions",
    &DAMAGE_REDUCTIONS_SHAPE,
    // One with an angle of 90, for all types, with a base of 0 and a factor of 1
    &[1, 0x42, 0xB4, 0, 0, 0, 0, 0, 0, 0, 0x3F, 0x80, 0, 0],
);
const ITEM_DAMAGE: Field = not(
    "item_damage",
    &Record(&[always("threshold", &Float), always("base", &Float), always("factor", &Float)]),
    &[0x3F, 0x80, 0, 0, 0, 0, 0, 0, 0x3F, 0x80, 0, 0],
);
const BLOCK_SOUND: Field = present("block_sound", &OPTIONAL_SOUND);
const DISABLED_SOUND: Field = present("disabled_sound", &OPTIONAL_SOUND);
static BLOCKS_ATTACKS1_21_5_SHAPE: Shape = Record(&[
    BLOCK_DELAY,
    DISABLED_TIME,
    DAMAGE_REDUCTIONS,
    ITEM_DAMAGE,
    present("bypassed_by", &Optional(&LATE_TAG_NAME)),
    BLOCK_SOUND,
    DISABLED_SOUND,
]);
static BLOCKS_ATTACKS26_1_SHAPE: Shape = Record(&[
    BLOCK_DELAY,
    DISABLED_TIME,
    DAMAGE_REDUCTIONS,
    ITEM_DAMAGE,
    present("bypassed_by", &Optional(&DAMAGE_TYPES)),
    BLOCK_SOUND,
    DISABLED_SOUND,
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PiercingWeapon.java
static PIERCING_WEAPON_SHAPE: Shape = Record(&[
    not("deals_knockback", &Bool, YES),
    not("dismounts", &Bool, NO),
    present("sound", &OPTIONAL_SOUND),
    present("hit_sound", &OPTIONAL_SOUND),
]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/KineticWeapon.java
static KINETIC_CONDITION: Shape =
    Optional(&Record(&[always("max_duration_ticks", &VarInt), not("min_speed", &Float, F0), not("min_relative_speed", &Float, F0)]));
static KINETIC_WEAPON_SHAPE: Shape = Record(&[
    not("contact_cooldown_ticks", &VarInt, &[10]),
    not("delay_ticks", &VarInt, &[0]),
    present("dismount_conditions", &KINETIC_CONDITION),
    present("knockback_conditions", &KINETIC_CONDITION),
    present("damage_conditions", &KINETIC_CONDITION),
    not("forward_movement", &Float, F0),
    not("damage_multiplier", &Float, F1),
    present("sound", &OPTIONAL_SOUND),
    present("hit_sound", &OPTIONAL_SOUND),
]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/SwingAnimation.java
static SWING_SHAPE: Shape = Record(&[not("type", &Shape::Enum(&SWINGS), &[1]), not("duration", &VarInt, &[6])]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotionContents.java
static POTION_CONTENTS1_20_5_SHAPE: Shape = Record(&[
    unhashed(&Rewritten(Rewrite::OptionalId(Role::Potion), &Optional(&VarInt))),
    unhashed(&Optional(&Int)),
    unhashed(&POTION_EFFECTS),
]);
static POTION_CONTENTS_SHAPE: Shape = Record(&[
    present("potion", &Rewritten(Rewrite::OptionalId(Role::Potion), &Optional(&Shape::KeyEnum(&POTIONS)))),
    present("custom_color", &Optional(&Int)),
    not("custom_effects", &POTION_EFFECTS, NONE),
    present("custom_name", &OPTIONAL_TEXT),
]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/SuspiciousStewEffect.java
static STEW_EFFECTS_SHAPE: Shape = Rewritten(
    Rewrite::Entries(Role::MobEffect),
    &List { of: &Record(&[always("id", &MOB_EFFECT), not("duration", &VarInt, &[0xA0, 1])]), max: ANY },
);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Filterable.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FilterableString.java
static FILTERABLE_TEXT: Shape = Record(&[always("raw", &Text), present("filtered", &OPTIONAL_TEXT)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FilterableComponent.java
static FILTERABLE_COMPONENT: Shape = Record(&[always("raw", &GIVEN_TEXT), present("filtered", &Optional(&TEXT_COMPONENT))]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/WritableBook.java
static WRITABLE_BOOK_SHAPE: Shape = Record(&[not("pages", &List { of: &FILTERABLE_TEXT, max: ANY }, NONE)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/WrittenBook.java
static WRITTEN_BOOK_SHAPE: Shape = Record(&[
    always("title", &FILTERABLE_TEXT),
    always("author", &Text),
    not("generation", &VarInt, &[0]),
    not("pages", &List { of: &FILTERABLE_COMPONENT, max: ANY }, NONE),
    not("resolved", &Bool, NO),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/trim/ArmorTrimMaterial26_3.java
static TRIM_MATERIAL26_3: Shape = Holder {
    of: &Record(&[always("palette_id", &LateKey), always("description", &TEXT_COMPONENT)]),
    registry: Registry::Synced("trim_material"),
};
/// A new id for the item that makes such a trim
static TRIM_ITEM: Shape = Rewritten(Rewrite::Id(Role::Item), &VarInt);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/trim/ArmorTrimMaterial1_20_5.java
static TRIM_MATERIAL1_20_5: Shape = Holder {
    of: &Record(&[unhashed(&Text), unhashed(&TRIM_ITEM), unhashed(&Float), unhashed(&NumberMap), unhashed(&TAG)]),
    registry: Registry::Synced("trim_material"),
};
static TRIM_MATERIAL1_21_2: Shape = Holder {
    of: &Record(&[unhashed(&Text), unhashed(&TRIM_ITEM), unhashed(&Float), unhashed(&TextMap), unhashed(&TAG)]),
    registry: Registry::Synced("trim_material"),
};
static TRIM_MATERIAL1_21_4: Shape = Holder {
    of: &Record(&[unhashed(&Text), unhashed(&TRIM_ITEM), unhashed(&TextMap), unhashed(&TAG)]),
    registry: Registry::Synced("trim_material"),
};
static TRIM_MATERIAL1_21_5: Shape = Holder {
    of: &Record(&[
        always("asset_name", &Text),
        not("override_armor_assets", &Hashed(&TextMap, armor_materials), NONE),
        always("description", &TEXT_COMPONENT),
    ]),
    registry: Registry::Synced("trim_material"),
};
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/trim/ArmorTrimPattern.java
static TRIM_PATTERN1_20_5: Shape = Holder {
    of: &Record(&[unhashed(&Text), unhashed(&TRIM_ITEM), unhashed(&TAG), unhashed(&Bool)]),
    registry: Registry::Synced("trim_pattern"),
};
static TRIM_PATTERN1_21_5: Shape = Holder {
    of: &Record(&[always("asset_id", &LateKey), always("description", &TEXT_COMPONENT), always("decal", &Bool)]),
    registry: Registry::Synced("trim_pattern"),
};
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/trim/ArmorTrim1_20_5.java
static TRIM1_20_5_SHAPE: Shape = Record(&[unhashed(&TRIM_MATERIAL1_20_5), unhashed(&TRIM_PATTERN1_20_5), IN_TOOLTIP]);
static TRIM1_21_2_SHAPE: Shape = Record(&[unhashed(&TRIM_MATERIAL1_21_2), unhashed(&TRIM_PATTERN1_20_5), IN_TOOLTIP]);
static TRIM1_21_4_SHAPE: Shape = Record(&[unhashed(&TRIM_MATERIAL1_21_4), unhashed(&TRIM_PATTERN1_20_5), IN_TOOLTIP]);
static TRIM1_21_5_SHAPE: Shape = Record(&[always("material", &TRIM_MATERIAL1_21_5), always("pattern", &TRIM_PATTERN1_21_5)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/trim/ArmorTrim26_3.java
static TRIM26_3_SHAPE: Shape = Record(&[always("material", &TRIM_MATERIAL26_3), always("pattern", &TRIM_PATTERN1_21_5)]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/EntityData.java
static ENTITY_DATA_SHAPE: Shape =
    Record(&[always("id", &Rewritten(Rewrite::Id(Role::Entity), &Id(Registry::Entities))), inlined(&COMPOUND)]);
/// The same without a new id: Java forgets the entities in a hive
static HIVE_ENTITY: Shape = Record(&[always("id", &Id(Registry::Entities)), inlined(&COMPOUND)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BlockEntityData.java
static BLOCK_ENTITY_DATA_SHAPE: Shape =
    Record(&[always("id", &Rewritten(Rewrite::Id(Role::BlockEntity), &Id(Registry::BlockEntities))), inlined(&COMPOUND)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Bee.java
static BEES1_20_5_SHAPE: Shape = List {
    of: &Record(&[not("entity_data", &COMPOUND, EMPTY_COMPOUND), always("ticks_in_hive", &VarInt), always("min_ticks_in_hive", &VarInt)]),
    max: ANY,
};
static BEES1_21_9_SHAPE: Shape = List {
    of: &Record(&[always("entity_data", &HIVE_ENTITY), always("ticks_in_hive", &VarInt), always("min_ticks_in_hive", &VarInt)]),
    max: ANY,
};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Instrument1_21_2.java
static INSTRUMENT1_21_2_SHAPE: Shape = Holder {
    of: &Record(&[
        always("sound_event", &SOUND),
        always("use_duration", &Float),
        always("range", &Float),
        always("description", &TEXT_COMPONENT),
    ]),
    registry: Registry::Synced("instrument"),
};
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Instrument1_20_5.java
static INSTRUMENT1_20_5_SHAPE: Shape =
    Holder { of: &Record(&[unhashed(&SOUND), unhashed(&VarInt), unhashed(&Float)]), registry: Registry::Synced("instrument") };
static INSTRUMENT26_3_SHAPE: Shape = Holder {
    of: &Record(&[
        always("sound_event", &SOUND),
        always("use_duration", &Float),
        always("range", &Float),
        not("durability_damage", &VarInt, &[0]),
        always("description", &TEXT_COMPONENT),
    ]),
    registry: Registry::Synced("instrument"),
};
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/JukeboxPlayable.java
static JUKEBOX_SONG: Shape = Holder {
    of: &Record(&[
        always("sound_event", &SOUND),
        always("description", &TAG),
        always("length_in_seconds", &Float),
        always("comparator_output", &VarInt),
    ]),
    registry: Registry::Synced("jukebox_song"),
};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/EitherHolderType.java
static JUKEBOX_BY_NAME: Shape = Either(&JUKEBOX_SONG, &LateKey);
static INSTRUMENT_BY_NAME: Shape = Either(&INSTRUMENT1_21_2_SHAPE, &LateKey);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/trim/ProvidesTrimMaterial1_20_5.java
static TRIM_MATERIAL_BY_NAME: Shape = Either(&TRIM_MATERIAL1_21_5, &LateKey);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/math/GlobalBlockPositionType.java
static GLOBAL_POSITION: Shape = Record(&[always("dimension", &LateKey), always("pos", &Position)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/LodestoneTracker.java
static LODESTONE_SHAPE: Shape = Record(&[present("target", &Optional(&GLOBAL_POSITION)), not("tracked", &Bool, YES)]);

static EXPLOSION: Shape = Record(&[
    always("shape", &Shape::Enum(&EXPLOSIONS)),
    not("colors", &INTS, NONE),
    not("fade_colors", &INTS, NONE),
    not("has_trail", &Bool, NO),
    not("has_twinkle", &Bool, NO),
]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Fireworks.java
static FIREWORKS_SHAPE: Shape = Record(&[
    Field { name: Some("flight_duration"), shape: &UnsignedByte, when: When::NotZero },
    not("explosions", &List { of: &EXPLOSION, max: ANY }, NONE),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ProfilePropertyType.java
static PROFILE_PROPERTIES: Shape =
    List { of: &Record(&[always("name", &Text), always("value", &Text), present("signature", &OPTIONAL_TEXT)]), max: ANY };
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/GameProfileType.java
static GAME_PROFILE: Shape =
    Record(&[present("name", &OPTIONAL_TEXT), present("id", &Optional(&Uuid)), not("properties", &PROFILE_PROPERTIES, NONE)]);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ResolvableProfileType.java
pub(crate) static RESOLVABLE_PROFILE: Shape = Record(&[
    inlined(&Either(&Record(&[always("id", &Uuid), always("name", &Text), not("properties", &PROFILE_PROPERTIES, NONE)]), &GAME_PROFILE)),
    present("texture", &OPTIONAL_KEY),
    present("cape", &OPTIONAL_KEY),
    present("elytra", &OPTIONAL_KEY),
    present("model", &Optional(&Words { no: "wide", yes: "slim" })),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BannerPattern.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BannerPatternLayer.java
static BANNER_LAYERS: Shape = List {
    of: &Record(&[
        always(
            "pattern",
            &Holder {
                of: &Record(&[always("asset_id", &LateKey), always("translation_key", &Text)]),
                registry: Registry::Synced("banner_pattern"),
            },
        ),
        always("color", &DYE_COLOR),
    ]),
    max: ANY,
};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ResolvableIntType.java
static RESOLVABLE_INT: Shape = Either(&Int, &KEY);
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ResolvableFloatType.java
static RESOLVABLE_FLOAT: Shape = Either(&Float, &KEY);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/SignText.java
static SIGN_LINES: Shape = Array { of: &TEXT_COMPONENT, length: 4 };
static SIGN_TEXT: Shape = Record(&[
    always("messages", &SIGN_LINES),
    present("filtered_messages", &Optional(&SIGN_LINES)),
    always("color", &DYE_COLOR),
    always("has_glowing_text", &Bool),
]);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/WolfVariant.java
pub(crate) static WOLF1_21: Shape = Holder {
    of: &Record(&[unhashed(&Text), unhashed(&Text), unhashed(&Text), unhashed(&HolderSet(Registry::Synced("worldgen/biome")))]),
    registry: Registry::Synced("wolf_variant"),
};
static PAINTING1_21_2: Shape = Holder {
    of: &Record(&[
        always("width", &VarInt),
        always("height", &VarInt),
        always("asset_id", &LateKey),
        present("title", &Optional(&Shape::Nbt(Nbt::TrustedText))),
        present("author", &Optional(&Shape::Nbt(Nbt::TrustedText))),
    ]),
    registry: Registry::Synced("painting_variant"),
};

/// Java fails for an end tag here
const WITHOUT_TAG: ErrorKind = ErrorKind::Malformed("a component without its data");

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/DebugStickState.java
fn debug_stick(mut states: Option<Compound>, rewriting: &Rewriting, _: &Copying<'_, '_>) -> Result<Option<Compound>, Error> {
    if let (Some(changed), Some(blocks)) = (&rewriting.data().changed_blocks, &rewriting.data().blocks) {
        let is_gone = |name: &str| blocks.id(name).is_none_or(|it| changed.contains(it));
        states.as_mut().ok_or(WITHOUT_TAG)?.retain(|name, _| !is_gone(&name.to_utf8()));
    }
    Ok(states)
}

/// To the client this is changed as if it was a text that shows an item
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/LockCode.java
fn lock(tag: Option<Compound>, rewriting: &Rewriting, copying: &Copying<'_, '_>) -> Result<Option<Compound>, Error> {
    if !rewriting.to_client || !rewriting.rules.has_texts() {
        return Ok(tag);
    }
    let mut tag = tag.ok_or(WITHOUT_TAG)?;
    tag.put("id", Tag::String("air".into()));
    text::handle_show_item(rewriting.rules, &mut *copying.connection()?, &mut tag)?;
    tag.remove("id");
    let Some(place) = tag.get_mut("items") else { return Ok(Some(tag)) };
    let items = rewriting.data().items.as_ref().ok_or(WITHOUT_TAG)?;
    let new_name = |it: &Tag| -> Result<Option<Tag>, Error> {
        let name = it.as_text().ok_or(WITHOUT_TAG)?.to_utf8();
        let id = items.id(&name).and_then(|it| items.ids.get(it));
        id.map(|it| Ok(Tag::String(full_name(items.mapped_name(it).ok_or(WITHOUT_TAG)?).into()))).transpose()
    };
    let names = match &*place {
        // The name of a tag
        Tag::String(name) if name.as_bytes().starts_with(b"#") => return Ok(Some(tag)),
        name @ Tag::String(_) => new_name(name)?.into_iter().collect(),
        Tag::List(names) => names.tags().iter().filter_map(|it| new_name(it).transpose()).collect::<Result<Vec<_>, _>>()?,
        _ => return Err(WITHOUT_TAG.into()),
    };
    *place = match <[Tag; 1]>::try_from(names) {
        Ok([name]) => name,
        Err(names) => Tag::List(NbtList::from_tags(names)),
    };
    Ok(Some(tag))
}

components! {
    CUSTOM_DATA "custom_data": field(&COMPOUND);
    MAX_STACK_SIZE "max_stack_size": field(&VarInt);
    MAX_DAMAGE "max_damage": field(&VarInt);
    DAMAGE "damage": field(&VarInt);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Unbreakable.java
    UNBREAKABLE1_20_5 "unbreakable": field(&Record(&[IN_TOOLTIP]));
    UNBREAKABLE1_21_5 "unbreakable": field(&Nothing);
    USE_EFFECTS "use_effects": field(&USE_EFFECTS_SHAPE);
    CUSTOM_NAME "custom_name": field(&TEXT_COMPONENT);
    MINIMUM_ATTACK_CHARGE "minimum_attack_charge": field(&Float);
    DAMAGE_TYPE1_21_11 "damage_type": field(&DAMAGE_TYPE_BY_NAME);
    DAMAGE_TYPE26_1 "damage_type": field(&Id(Registry::Synced("damage_type")));
    ITEM_NAME "item_name": field(&TEXT_COMPONENT);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/ItemModel.java
    ITEM_MODEL "item_model": changes(&Rewritten(Rewrite::ItemName, &Shape::Key));
    LORE "lore": field(&List { of: &TEXT_COMPONENT, max: 256 });
    RARITY "rarity": field(&Shape::Enum(&RARITIES));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Enchantments.java
    ENCHANTMENTS1_20_5 "enchantments": field(&Record(&[unhashed(&Levels(Registry::Synced("enchantment"))), IN_TOOLTIP]));
    ENCHANTMENTS1_21_5 "enchantments": field(&Levels(Registry::Synced("enchantment")));
    CAN_PLACE_ON1_20_5 "can_place_on": ADVENTURE1_20_5;
    CAN_BREAK1_20_5 "can_break": ADVENTURE1_20_5;
    CAN_PLACE_ON1_21_5 "can_place_on": ADVENTURE1_21_5;
    CAN_BREAK1_21_5 "can_break": ADVENTURE1_21_5;
    CAN_PLACE_ON1_21_11 "can_place_on": ADVENTURE;
    CAN_BREAK1_21_11 "can_break": ADVENTURE;
    ATTRIBUTE_MODIFIERS1_20_5 "attribute_modifiers": changes(&ATTRIBUTE_MODIFIERS1_20_5_SHAPE);
    ATTRIBUTE_MODIFIERS1_21 "attribute_modifiers": changes(&Record(&[unhashed(&ATTRIBUTE_MODIFIERS1_21_SHAPE), IN_TOOLTIP]));
    ATTRIBUTE_MODIFIERS1_21_5 "attribute_modifiers": changes(&ATTRIBUTE_MODIFIERS1_21_SHAPE);
    ATTRIBUTE_MODIFIERS1_21_6 "attribute_modifiers": changes(&ATTRIBUTE_MODIFIERS_SHAPE);
    CUSTOM_MODEL_DATA1_20_5 "custom_model_data": field(&VarInt);
    CUSTOM_MODEL_DATA1_21_4 "custom_model_data": field(&CUSTOM_MODEL_DATA_SHAPE);
    HIDE_ADDITIONAL_TOOLTIP "hide_additional_tooltip": field(&Nothing);
    HIDE_TOOLTIP "hide_tooltip": field(&Nothing);
    TOOLTIP_DISPLAY1_21_5 "tooltip_display": changes(&TOOLTIP_DISPLAY1_21_5_SHAPE);
    TOOLTIP_DISPLAY26_4 "tooltip_display": changes(&TOOLTIP_DISPLAY26_4_SHAPE);
    REPAIR_COST "repair_cost": field(&VarInt);
    CREATIVE_SLOT_LOCK "creative_slot_lock": field(&Nothing);
    ENCHANTMENT_GLINT_OVERRIDE "enchantment_glint_override": field(&Bool);
    INTANGIBLE_PROJECTILE "intangible_projectile": field(&TAG);
    FOOD1_20_5 "food": field(&FOOD1_20_5_SHAPE);
    FOOD1_21 "food": field(&FOOD1_21_SHAPE);
    FOOD1_21_2 "food": field(&FOOD_SHAPE);
    CONSUMABLE1_21_2 "consumable": changes(&CONSUMABLE1_21_2_SHAPE);
    CONSUMABLE1_21_5 "consumable": changes(&CONSUMABLE1_21_5_SHAPE);
    CONSUMABLE1_21_11 "consumable": changes(&CONSUMABLE1_21_2_SHAPE);
    CONSUMABLE26_3 "consumable": changes(&CONSUMABLE26_3_SHAPE);
    CONSUMABLE26_4 "consumable": changes(&CONSUMABLE26_4_SHAPE);
    USE_COOLDOWN "use_cooldown": changes(&USE_COOLDOWN_SHAPE);
    FIRE_RESISTANT "fire_resistant": field(&Nothing);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/DamageResistant1_21_2.java
    DAMAGE_RESISTANT1_21_2 "damage_resistant": field(&Record(&[always("types", &TAG_NAME)]));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/DamageResistant26_1.java
    DAMAGE_RESISTANT26_1 "damage_resistant": field(&Record(&[always("types", &DAMAGE_TYPES)]));
    TOOL1_20_5 "tool": changes(&TOOL1_20_5_SHAPE);
    TOOL1_21_5 "tool": changes(&TOOL_SHAPE);
    WEAPON "weapon": field(&WEAPON_SHAPE);
    ATTACK_RANGE "attack_range": field(&ATTACK_RANGE_SHAPE);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Enchantable.java
    ENCHANTABLE "enchantable": field(&Record(&[always("value", &VarInt)]));
    EQUIPPABLE1_21_2 "equippable": changes(&EQUIPPABLE1_21_2_SHAPE);
    EQUIPPABLE1_21_5 "equippable": changes(&EQUIPPABLE1_21_5_SHAPE);
    EQUIPPABLE1_21_6 "equippable": changes(&EQUIPPABLE1_21_6_SHAPE);
    EQUIPPABLE26_4 "equippable": changes(&EQUIPPABLE26_4_SHAPE);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Repairable.java
    REPAIRABLE "repairable": changes(&Record(&[always("items", &Rewritten(Rewrite::Ids(Role::Item), &HolderSet(Registry::Items)))]));
    GLIDER "glider": field(&Nothing);
    TOOLTIP_STYLE "tooltip_style": field(&KEY);
    DEATH_PROTECTION1_21_2 "death_protection": changes(&Record(&[not("death_effects", &CONSUME_EFFECTS1_21_2, NONE)]));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/DeathProtection.java
    DEATH_PROTECTION26_3 "death_protection": changes(&Record(&[not("death_effects", &CONSUME_EFFECTS26_3, NONE)]));
    BLOCKS_ATTACKS1_21_5 "blocks_attacks": changes(&BLOCKS_ATTACKS1_21_5_SHAPE);
    BLOCKS_ATTACKS26_1 "blocks_attacks": changes(&BLOCKS_ATTACKS26_1_SHAPE);
    PIERCING_WEAPON "piercing_weapon": changes(&PIERCING_WEAPON_SHAPE);
    KINETIC_WEAPON "kinetic_weapon": changes(&KINETIC_WEAPON_SHAPE);
    SWING_ANIMATION "swing_animation": field(&SWING_SHAPE);
    ATTACK_ANIMATION "attack_animation": field(&SWING_SHAPE);
    INTERACT_ANIMATION "interact_animation": field(&SWING_SHAPE);
    ADDITIONAL_TRADE_COST "additional_trade_cost": field(&VarInt);
    BLOCK_TRANSFORMER "block_transformer": field(&Id(Registry::Synced("block_transformer")));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/VillagerFood.java
    VILLAGER_FOOD "villager_food": field(&Record(&[always("nutrition", &VarInt)]));
    DISPENSE_BEHAVIOR "dispense_behavior": field(&TAG);
    STORED_ENCHANTMENTS1_20_5 "stored_enchantments":
        field(&Record(&[unhashed(&Levels(Registry::Synced("enchantment"))), IN_TOOLTIP]));
    STORED_ENCHANTMENTS1_21_5 "stored_enchantments": field(&Levels(Registry::Synced("enchantment")));
    DYE "dye": field(&DYE_COLOR);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/DyedColor.java
    DYED_COLOR1_20_5 "dyed_color": field(&Record(&[unhashed(&Int), IN_TOOLTIP]));
    DYED_COLOR1_21_5 "dyed_color": field(&Int);
    MAP_COLOR "map_color": field(&Int);
    MAP_ID "map_id": field(&VarInt);
    MAP_DECORATIONS "map_decorations": field(&COMPOUND);
    MAP_POST_PROCESSING "map_post_processing": field(&VarInt);
    POTION_CONTENTS1_20_5 "potion_contents": changes(&POTION_CONTENTS1_20_5_SHAPE);
    POTION_CONTENTS1_21_2 "potion_contents": changes(&POTION_CONTENTS_SHAPE);
    POTION_DURATION_SCALE "potion_duration_scale": field(&Float);
    SUSPICIOUS_STEW_EFFECTS "suspicious_stew_effects": changes(&STEW_EFFECTS_SHAPE);
    WRITABLE_BOOK_CONTENT "writable_book_content": field(&WRITABLE_BOOK_SHAPE);
    WRITTEN_BOOK_CONTENT "written_book_content": changes(&Rewritten(Rewrite::Texts, &WRITTEN_BOOK_SHAPE));
    TRIM1_20_5 "trim": changes(&TRIM1_20_5_SHAPE);
    TRIM1_21_2 "trim": changes(&TRIM1_21_2_SHAPE);
    TRIM1_21_4 "trim": changes(&TRIM1_21_4_SHAPE);
    TRIM1_21_5 "trim": field(&TRIM1_21_5_SHAPE);
    TRIM26_3 "trim": field(&TRIM26_3_SHAPE);
    DEBUG_STICK_STATE "debug_stick_state": changes(&Rewritten(Rewrite::Compound(debug_stick), &COMPOUND));
    ENTITY_DATA1_20_5 "entity_data": field(&COMPOUND);
    ENTITY_DATA1_21_9 "entity_data": changes(&ENTITY_DATA_SHAPE);
    BUCKET_ENTITY_DATA "bucket_entity_data": field(&COMPOUND);
    BLOCK_ENTITY_DATA1_20_5 "block_entity_data": field(&COMPOUND);
    BLOCK_ENTITY_DATA1_21_9 "block_entity_data": changes(&BLOCK_ENTITY_DATA_SHAPE);
    INSTRUMENT1_20_5 "instrument": changes(&INSTRUMENT1_20_5_SHAPE);
    INSTRUMENT1_21_2 "instrument": changes(&INSTRUMENT1_21_2_SHAPE);
    INSTRUMENT1_21_5 "instrument": changes(&INSTRUMENT_BY_NAME);
    INSTRUMENT26_1 "instrument": changes(&INSTRUMENT1_21_2_SHAPE);
    INSTRUMENT26_3 "instrument": changes(&INSTRUMENT26_3_SHAPE);
    PROVIDES_TRIM_MATERIAL1_21_5 "provides_trim_material": field(&TRIM_MATERIAL_BY_NAME);
    PROVIDES_TRIM_MATERIAL26_1 "provides_trim_material": field(&TRIM_MATERIAL1_21_5);
    PROVIDES_TRIM_MATERIAL26_3 "provides_trim_material": field(&TRIM_MATERIAL26_3);
    OMINOUS_BOTTLE_AMPLIFIER "ominous_bottle_amplifier": field(&VarInt);
    JUKEBOX_PLAYABLE1_21 "jukebox_playable": changes(&Record(&[unhashed(&JUKEBOX_BY_NAME), IN_TOOLTIP]));
    JUKEBOX_PLAYABLE1_21_5 "jukebox_playable": changes(&JUKEBOX_BY_NAME);
    JUKEBOX_PLAYABLE26_1 "jukebox_playable": changes(&JUKEBOX_SONG);
    PROVIDES_BANNER_PATTERNS1_21_5 "provides_banner_patterns": field(&TAG_NAME);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/ProvidesBannerPatterns.java
    PROVIDES_BANNER_PATTERNS26_1 "provides_banner_patterns": field(&HolderSet(Registry::Synced("banner_pattern")));
    RECIPES "recipes": field(&TAG);
    LODESTONE_TRACKER "lodestone_tracker": field(&LODESTONE_SHAPE);
    FIREWORK_EXPLOSION "firework_explosion": field(&EXPLOSION);
    FIREWORKS "fireworks": field(&FIREWORKS_SHAPE);
    PROFILE1_20_5 "profile": field(&GAME_PROFILE);
    PROFILE1_21_9 "profile": field(&RESOLVABLE_PROFILE);
    NOTE_BLOCK_SOUND "note_block_sound": field(&KEY);
    BANNER_PATTERNS "banner_patterns": field(&BANNER_LAYERS);
    BASE_COLOR "base_color": field(&DYE_COLOR);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotDecorations1_20_5.java
    POT_DECORATIONS1_20_5 "pot_decorations": changes(&Hashed(&List { of: &TRIM_ITEM, max: ANY }, pot_sides));
    POT_DECORATIONS26_3 "pot_decorations": items(Items::Sides(&["back", "left", "right", "front"]));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BlockStateProperties.java
    BLOCK_STATE "block_state": field(&TextMap);
    BEES1_20_5 "bees": field(&BEES1_20_5_SHAPE);
    BEES1_21_9 "bees": field(&BEES1_21_9_SHAPE);
    LOCK1_20_5 "lock": field(&TAG);
    LOCK1_21_2 "lock": changes(&Rewritten(Rewrite::Compound(lock), &COMPOUND));
    CONTAINER_LOOT "container_loot": field(&COMPOUND);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BreakSound.java
    BREAK_SOUND "break_sound": changes(&SOUND);
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Compostable.java
    COMPOSTABLE "compostable": field(&Record(&[always("layers", &RESOLVABLE_INT)]));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/CookingFuel.java
    COOKING_FUEL "cooking_fuel": field(&Record(&[always("burn_time", &RESOLVABLE_INT), always("speed_multiplier", &RESOLVABLE_FLOAT)]));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/BrewingFuel.java
    BREWING_FUEL "brewing_fuel": field(&Record(&[always("uses", &RESOLVABLE_INT), always("speed_multiplier", &RESOLVABLE_FLOAT)]));
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/MobVisibility.java
    MOB_VISIBILITY "mob_visibility":
        field(&Record(&[always("targeting_entity_types", &HolderSet(Registry::Entities)), always("visibility", &Float)]));
    PROVIDES_POTTERY_PATTERN "provides_pottery_pattern": field(&Id(Registry::Synced("decorated_pot_pattern")));
    SIGN_TEXT_FRONT "sign_text_front": changes(&Rewritten(Rewrite::Texts, &SIGN_TEXT));
    SIGN_TEXT_BACK "sign_text_back": changes(&Rewritten(Rewrite::Texts, &SIGN_TEXT));
    WAXED "waxed": field(&Nothing);
    CUSHION_COLOR "cushion/color": field(&DYE_COLOR);
    VILLAGER_VARIANT "villager/variant": field(&Shape::KeyEnum(&VILLAGERS));
    WOLF_VARIANT "wolf/variant": field(&Id(Registry::Synced("wolf_variant")));
    WOLF_SOUND_VARIANT "wolf/sound_variant": field(&Id(Registry::Synced("wolf_sound_variant")));
    WOLF_COLLAR "wolf/collar": field(&DYE_COLOR);
    FOX_VARIANT "fox/variant": field(&Shape::Enum(&FOXES));
    SALMON_SIZE "salmon/size": field(&Shape::Enum(&SALMONS));
    PARROT_VARIANT "parrot/variant": field(&Shape::Enum(&PARROTS));
    TROPICAL_FISH_PATTERN "tropical_fish/pattern": field(&Hashed(&VarInt, fish_pattern));
    TROPICAL_FISH_BASE_COLOR "tropical_fish/base_color": field(&DYE_COLOR);
    TROPICAL_FISH_PATTERN_COLOR "tropical_fish/pattern_color": field(&DYE_COLOR);
    MOOSHROOM_VARIANT "mooshroom/variant": field(&Shape::Enum(&MOOSHROOMS));
    RABBIT_VARIANT "rabbit/variant": field(&Shape::Enum(&RABBITS));
    PIG_VARIANT "pig/variant": field(&Id(Registry::Synced("pig_variant")));
    COW_VARIANT "cow/variant": field(&Id(Registry::Synced("cow_variant")));
    CHICKEN_VARIANT1_21_5 "chicken/variant": field(&CHICKEN_BY_NAME);
    CHICKEN_VARIANT26_1 "chicken/variant": field(&Id(Registry::Synced("chicken_variant")));
    ZOMBIE_NAUTILUS_VARIANT1_21_11 "zombie_nautilus/variant": field(&ZOMBIE_NAUTILUS_BY_NAME);
    ZOMBIE_NAUTILUS_VARIANT26_1 "zombie_nautilus/variant": field(&Id(Registry::Synced("zombie_nautilus_variant")));
    FROG_VARIANT "frog/variant": field(&Id(Registry::Synced("frog_variant")));
    HORSE_VARIANT "horse/variant": field(&Shape::Enum(&HORSES));
    PAINTING_VARIANT "painting/variant": field(&PAINTING1_21_2);
    LLAMA_VARIANT "llama/variant": field(&Shape::Enum(&LLAMAS));
    AXOLOTL_VARIANT "axolotl/variant": field(&Shape::Enum(&AXOLOTLS));
    CAT_VARIANT "cat/variant": field(&Id(Registry::Synced("cat_variant")));
    CAT_COLLAR "cat/collar": field(&DYE_COLOR);
    SHEEP_COLOR "sheep/color": field(&DYE_COLOR);
    SHULKER_COLOR "shulker/color": field(&DYE_COLOR);
    PIG_SOUND_VARIANT "pig/sound_variant": field(&Id(Registry::Synced("pig_sound_variant")));
    COW_SOUND_VARIANT "cow/sound_variant": field(&Id(Registry::Synced("cow_sound_variant")));
    CHICKEN_SOUND_VARIANT "chicken/sound_variant": field(&Id(Registry::Synced("chicken_sound_variant")));
    CAT_SOUND_VARIANT "cat/sound_variant": field(&Id(Registry::Synced("cat_sound_variant")));
    // Those that Java has for each version anew
    CONTAINER1_20_5 "container": items(Items::List { of: ItemFormat::Full, max: 256 });
    CONTAINER1_21_2 "container": items(Items::Slots { of: ItemFormat::Full, max: 256 });
    CONTAINER26_1 "container": items(Items::Slots { of: ItemFormat::OptionalTemplate, max: 256 });
    CHARGED_PROJECTILES1_20_5 "charged_projectiles": items(Items::List { of: ItemFormat::Full, max: 1024 });
    CHARGED_PROJECTILES26_1 "charged_projectiles": items(Items::List { of: ItemFormat::Template, max: 1024 });
    BUNDLE_CONTENTS1_20_5 "bundle_contents": items(Items::List { of: ItemFormat::Full, max: 1024 });
    BUNDLE_CONTENTS26_1 "bundle_contents": items(Items::List { of: ItemFormat::Template, max: 1024 });
    USE_REMAINDER1_21_2 "use_remainder": items(Items::One(ItemFormat::Full));
    USE_REMAINDER26_1 "use_remainder": items(Items::One(ItemFormat::Template));
    SULFUR_CUBE_CONTENT26_2 "sulfur_cube_content": items(Items::One(ItemFormat::Template));
}

/// The pattern of a trim outside of an item
pub(crate) static TRIM_PATTERN: crate::types::Named<ShapeType> =
    crate::types::Named::new("TRIM_PATTERN1_21_5", ShapeType(&TRIM_PATTERN1_21_5, &crate::version_types::COMPONENTS_26_4));

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a step changes something in it. The depth is for shapes that contain themselves.
    fn has_changes(shape: &Shape, depth: u32) -> bool {
        depth > 0
            && match shape {
                Rewritten(..) => true,
                Optional(of) | Shape::Nested(of) | List { of, .. } | Array { of, .. } | Set { of, .. } | If { of, .. } => {
                    has_changes(of, depth - 1)
                }
                Holder { of, .. } | Hashed(of, _) => has_changes(of, depth - 1),
                Record(fields) => fields.iter().any(|it| has_changes(it.shape, depth - 1)),
                Either(left, right) => has_changes(left, depth - 1) || has_changes(right, depth - 1),
                Choice { shapes, .. } => shapes.iter().any(|it| has_changes(it, depth - 1)),
                _ => false,
            }
    }

    #[test]
    fn components_know_whether_they_change() {
        for component in ALL {
            if let Content::Value(shape) = component.content {
                assert_eq!(has_changes(shape, 12), component.is_rewritable, "{}", component.name);
            }
        }
    }
}
