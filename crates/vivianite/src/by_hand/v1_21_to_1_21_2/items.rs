use crate::data::Mapped;
use crate::generated::v1_21_to_1_21_2::RULES;
use crate::item::components::{CONSUMABLE1_21_2, FOOD1_21, FOOD1_21_2, LOCK1_20_5, LOCK1_21_2, USE_REMAINDER1_21_2};
use crate::item::{Data, Entries, Item, OptionalItemType};
use crate::java::{NULL, Tags};
use crate::json::Json;
use crate::nbt::{Compound, Tag, Text};
use crate::rewriter;
use crate::text::convert::plain_to_json;
use crate::types::effects::{ApplyStatusEffects, CONSUME_EFFECTS, ConsumeEffect, ConsumeValue, POTION_EFFECT, PotionEffect};
use crate::types::{BOOLEAN, FLOAT, Holder, Named, SOUND_EVENT, SoundEvent, TAG, Type, VAR_INT};
use crate::version_types::{TYPES_1_21, TYPES_1_21_2};
use crate::{Context, Error, Input};

/// `ItemUseAnimation` of eating
const EAT: i32 = 1;
/// How long it takes if nobody has said it
const SECONDS: f32 = 1.6;

/// What stays the same in a component of food
struct Food {
    nutrition: i32,
    saturation: f32,
    can_always_eat: bool,
}

impl Food {
    fn read(input: &mut Input<'_>) -> Result<Self, Error> {
        Ok(Self { nutrition: VAR_INT.read(input)?, saturation: FLOAT.read(input)?, can_always_eat: BOOLEAN.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        VAR_INT.write(output, &self.nutrition)?;
        FLOAT.write(output, &self.saturation)?;
        BOOLEAN.write(output, &self.can_always_eat)
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FoodProperties1_20_5.java
struct FoodBefore {
    food: Food,
    eat_seconds: f32,
    converts_to: Option<Item>,
    effects: Vec<(PotionEffect, f32)>,
}

impl FoodBefore {
    /// The item in it is one of the client or one of the server, depending on who has done something with it last
    fn read(bytes: &[u8], item: &Named<OptionalItemType>) -> Result<Self, Error> {
        let input = &mut Input::new(bytes, Input::CLIENTBOUND_DEPTH);
        let (food, eat_seconds, converts_to) = (Food::read(input)?, FLOAT.read(input)?, item.read(input)?);
        let count = VAR_INT.read(input)?;
        let effects = (0..count).map(|_| Ok((POTION_EFFECT.read(input)?, FLOAT.read(input)?))).collect::<Result<_, Error>>()?;
        Ok(Self { food, eat_seconds, converts_to, effects })
    }

    fn write(&self, item: &Named<OptionalItemType>) -> Result<Data, Error> {
        let mut bytes = Vec::new();
        self.food.write(&mut bytes)?;
        FLOAT.write(&mut bytes, &self.eat_seconds)?;
        item.write(&mut bytes, &self.converts_to)?;
        crate::types::VarInt::put_length(&mut bytes, self.effects.len())?;
        for (effect, probability) in &self.effects {
            POTION_EFFECT.write(&mut bytes, effect)?;
            FLOAT.write(&mut bytes, probability)?;
        }
        Ok(Data::Bytes(bytes))
    }
}

/// What is left of food that was eaten is an item too. This is the only step where it is a part of the food.
pub(crate) fn handle_remainder(
    components: &mut Entries,
    (before, after): (&Named<OptionalItemType>, &Named<OptionalItemType>),
    handle: impl FnOnce(&mut Item) -> Result<(), Error>,
) -> Result<(), Error> {
    let Some(Data::Bytes(bytes)) = components.get_mut(&FOOD1_21) else { return Ok(()) };
    let mut food = FoodBefore::read(bytes, before)?;
    if let Some(it) = &mut food.converts_to {
        handle(it)?;
    }
    if let Data::Bytes(it) = food.write(after)? {
        *bytes = it;
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.handleItemDataComponentsToClient/3 food #a0a4fd04
pub(crate) fn remainder_to_client(components: &mut Entries, context: &mut Context<'_>) -> Result<(), Error> {
    handle_remainder(components, (&TYPES_1_21.optional_item, &TYPES_1_21_2.optional_item), |it| {
        rewriter::item::to_client(RULES, context, it, false)
    })
}

/// How something is eaten is no longer a part of the food
// Instead of: BlockItemPacketRewriter1_21_2.updateItemData/1 FOOD1_21 #6624eb5b
pub(crate) fn split_food(components: &mut Entries) -> Result<(), Error> {
    let ids = components.lookup();
    let bytes = match components.remove(&FOOD1_21) {
        None => return Ok(()),
        Some(Data::Bytes(it)) => it,
        Some(_) => {
            for it in [&FOOD1_21_2, &CONSUMABLE1_21_2, &USE_REMAINDER1_21_2] {
                components.set_removed(it);
            }
            return Ok(());
        }
    };
    let FoodBefore { food, eat_seconds, converts_to, effects } = FoodBefore::read(&bytes, &TYPES_1_21_2.optional_item)?;

    let mut consumable = Vec::new();
    FLOAT.write(&mut consumable, &eat_seconds)?;
    VAR_INT.write(&mut consumable, &EAT)?;
    let sound = SoundEvent { identifier: "minecraft:entity.generic.eat".to_owned(), fixed_range: None };
    SOUND_EVENT.write(&mut consumable, &Holder::Direct(sound))?;
    BOOLEAN.write(&mut consumable, &true)?;
    let of_one = |(effect, probability)| ConsumeEffect {
        id: 0,
        value: ConsumeValue::Apply(ApplyStatusEffects { effects: vec![effect], probability }),
    };
    CONSUME_EFFECTS.write(&mut consumable, &effects.into_iter().map(of_one).collect())?;
    components.set(&CONSUMABLE1_21_2, Data::Bytes(consumable), ids);
    if converts_to.is_some() {
        components.set(&USE_REMAINDER1_21_2, Data::Items(vec![converts_to]), ids);
    }

    let mut bytes = Vec::new();
    food.write(&mut bytes)?;
    components.set(&FOOD1_21_2, Data::Bytes(bytes), ids);
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.downgradeItemData/1 FOOD1_21_2 #da454341
pub(crate) fn join_food(components: &mut Entries) -> Result<(), Error> {
    let bytes = match components.remove(&FOOD1_21_2) {
        None => return Ok(()),
        Some(Data::Bytes(it)) => it,
        Some(_) => {
            components.set_removed(&FOOD1_21);
            return Ok(());
        }
    };
    let food = Food::read(&mut Input::new(&bytes, Input::CLIENTBOUND_DEPTH))?;
    let mut joined = FoodBefore { food, eat_seconds: SECONDS, converts_to: None, effects: Vec::new() };
    if let Some(consumable) = components.bytes(&CONSUMABLE1_21_2) {
        let input = &mut Input::new(consumable, Input::CLIENTBOUND_DEPTH);
        joined.eat_seconds = FLOAT.read(input)?;
        VAR_INT.read(input)?;
        SOUND_EVENT.read(input)?;
        BOOLEAN.read(input)?;
        for effect in CONSUME_EFFECTS.read(input)? {
            if let ConsumeValue::Apply(ApplyStatusEffects { effects, probability }) = effect.value {
                joined.effects.extend(effects.into_iter().map(|it| (it, probability)));
            }
        }
    }
    if let Some(Data::Items(items)) = components.get(&USE_REMAINDER1_21_2) {
        joined.converts_to = items.first().cloned().flatten();
    }
    components.set(&FOOD1_21, joined.write(&TYPES_1_21.optional_item)?, components.lookup());
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_2.updateItemData/1 LOCK1_20_5 #8459f5ed
pub(crate) fn lock_with_predicate(components: &mut Entries) -> Result<(), Error> {
    components.replace_value((&LOCK1_20_5, TAG), (&LOCK1_21_2, crate::types::COMPOUND_TAG), |lock| {
        let lock = lock.as_ref().and_then(Tag::as_text).ok_or(NULL)?.to_utf8().into_owned();
        let (mut predicate, mut components) = (Compound::new(), Compound::new());
        components.put("custom_name", Tag::String(plain_to_json(&lock).to_text()));
        predicate.put("components", Tag::Compound(components));
        Ok(Some(Some(predicate)))
    })
}

/// Only what `lock_with_predicate` has written can be a name again
// Instead of: BlockItemPacketRewriter1_21_2.downgradeItemData/1 LOCK1_21_2 #0b70c3d3
pub(crate) fn lock_with_name(components: &mut Entries) -> Result<(), Error> {
    components.replace_value((&LOCK1_21_2, crate::types::COMPOUND_TAG), (&LOCK1_20_5, TAG), |predicate| {
        let mut predicate = predicate.ok_or(NULL)?;
        let Some(components) = predicate.compound_mut("components") else { return Ok(None) };
        let Some(Tag::String(name)) = rewriter::nbt::find(components, "custom_name") else { return Ok(None) };
        let mut plain = Vec::new();
        let is_plain = name.as_bytes() != b"null" && Json::parse_text(name).is_ok_and(|it| append_plain(&mut plain, &it));
        Ok(is_plain.then(|| Some(Tag::String(Text::from_bytes(plain)))))
    })
}

/// The depth is that of what was parsed
fn append_plain(plain: &mut Vec<u8>, element: &Json) -> bool {
    let (text, extra) = match element {
        Json::Array(all) => return all.iter().all(|it| append_plain(plain, it)),
        Json::Object(it) => (it.get("text"), it.get("extra")),
        it => (Some(it), None),
    };
    let Some(Json::Text(text)) = text else { return false };
    plain.extend_from_slice(text.as_bytes());
    extra.is_none_or(|it| matches!(it, Json::Array(_)) && append_plain(plain, it))
}

// Instead of: ComponentRewriter1_21_2.convertAttributes/2 #61df2581
pub(crate) fn convert_attributes(components: &mut Compound, mappings: Option<&'static Mapped>) -> Result<(), Error> {
    let Some(attributes) = rewriter::nbt::find_compound(components, "attribute_modifiers") else { return Ok(()) };
    let modifiers = rewriter::nbt::compounds(attributes, "modifiers").ok_or(NULL)?;
    let mut failed = None;
    let mut is_known = Vec::new();
    for modifier in modifiers {
        let name = modifier.text("type").ok_or(NULL);
        let new = name.map_err(Error::from).and_then(|it| crate::java::new_name_of(mappings, &it));
        is_known.push(matches!(new, Ok(Some(_))));
        match new {
            Ok(Some(new)) => drop(modifier.put("type", Tag::String((&*new).into()))),
            Ok(None) => {}
            Err(error) => failed = failed.or(Some(error)),
        }
    }
    failed.map_or(Ok(()), Err)?;
    let mut is_known = is_known.into_iter();
    if let Some(Tag::List(list)) = attributes.get_mut("modifiers") {
        list.retain_mut(|_| is_known.next().unwrap_or(true));
    }
    Ok(())
}

/// Level 0 isn't allowed any more. The levels may also stand in the component itself.
// Instead of: ComponentRewriter1_21_2.removeZeroLevels/1 #b35c6c1e
pub(crate) fn remove_zero_levels(enchantments: Option<&mut Compound>) -> Result<(), Error> {
    rewriter::text::retain_enchantments(enchantments, |_, level| !(crate::java::is_number(level) && crate::java::tag_to_int(level) == 0));
    Ok(())
}
