//! Effects of potions, and what happens when somebody uses up an item

use super::{Array, FLOAT, HOLDER_SET, HolderSet, Named, Of, SOUND_EVENT, SoundEvent, Type, VAR_INT};
use super::{BOOLEAN, Holder};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotionEffectData.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PotionEffectData {
    pub(crate) amplifier: i32,
    pub(crate) duration: i32,
    pub(crate) ambient: bool,
    pub(crate) show_particles: bool,
    pub(crate) show_icon: bool,
    /// The weaker one that is left when this one has ended
    pub(crate) hidden_effect: Option<Box<PotionEffectData>>,
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotionEffect.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PotionEffect {
    pub(crate) effect: i32,
    pub(crate) effect_data: PotionEffectData,
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/consumable/ApplyStatusEffects.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ApplyStatusEffects {
    pub(crate) effects: Vec<PotionEffect>,
    pub(crate) probability: f32,
}

/// What Java writes first says which kind it is, but it takes that from a tag of the client together with the value
#[derive(Debug, Clone)]
pub(crate) struct ConsumeEffect {
    pub(crate) id: i32,
    pub(crate) value: ConsumeValue,
}

/// The kinds of 1.21.2 to 26.2
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/consumable/ConsumeEffect.java
#[derive(Debug, Clone)]
pub(crate) enum ConsumeValue {
    Apply(ApplyStatusEffects),
    Remove(HolderSet),
    ClearAll,
    TeleportRandomly(f32),
    PlaySound(Holder<SoundEvent>),
}

boxed!(PotionEffectData, PotionEffect, Vec<PotionEffect>, ApplyStatusEffects, ConsumeEffect, Vec<ConsumeEffect>);

#[derive(Debug, Clone, Copy)]
pub(crate) struct PotionEffectDataType;

impl Type for PotionEffectDataType {
    type Value = PotionEffectData;

    fn read(&self, input: &mut Input<'_>) -> Result<PotionEffectData, Error> {
        Ok(PotionEffectData {
            amplifier: VAR_INT.read(input)?,
            duration: VAR_INT.read(input)?,
            ambient: BOOLEAN.read(input)?,
            show_particles: BOOLEAN.read(input)?,
            show_icon: BOOLEAN.read(input)?,
            hidden_effect: input
                .nested(|input| if BOOLEAN.read(input)? { self.read(input).map(|it| Some(Box::new(it))) } else { Ok(None) })?,
        })
    }

    fn write(&self, output: &mut Vec<u8>, value: &PotionEffectData) -> Result<(), Error> {
        // As deep as it was read
        let mut next = Some(value);
        while let Some(it) = next {
            VAR_INT.write(output, &it.amplifier)?;
            VAR_INT.write(output, &it.duration)?;
            for it in [it.ambient, it.show_particles, it.show_icon, it.hidden_effect.is_some()] {
                BOOLEAN.write(output, &it)?;
            }
            next = it.hidden_effect.as_deref();
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PotionEffectType;

impl Type for PotionEffectType {
    type Value = PotionEffect;

    fn read(&self, input: &mut Input<'_>) -> Result<PotionEffect, Error> {
        Ok(PotionEffect { effect: VAR_INT.read(input)?, effect_data: PotionEffectDataType.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &PotionEffect) -> Result<(), Error> {
        VAR_INT.write(output, &value.effect)?;
        PotionEffectDataType.write(output, &value.effect_data)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ConsumeEffectType;

impl Type for ConsumeEffectType {
    type Value = ConsumeEffect;

    fn read(&self, input: &mut Input<'_>) -> Result<ConsumeEffect, Error> {
        let id = VAR_INT.read(input)?;
        let value = match id {
            0 => ConsumeValue::Apply(ApplyStatusEffects { effects: POTION_EFFECTS.read(input)?, probability: FLOAT.read(input)? }),
            1 => ConsumeValue::Remove(HOLDER_SET.read(input)?),
            2 => ConsumeValue::ClearAll,
            3 => ConsumeValue::TeleportRandomly(FLOAT.read(input)?),
            4 => ConsumeValue::PlaySound(SOUND_EVENT.read(input)?),
            _ => return Err(ErrorKind::Malformed("an effect of an item").into()),
        };
        Ok(ConsumeEffect { id, value })
    }

    fn write(&self, output: &mut Vec<u8>, effect: &ConsumeEffect) -> Result<(), Error> {
        VAR_INT.write(output, &effect.id)?;
        match &effect.value {
            ConsumeValue::Apply(it) => {
                POTION_EFFECTS.write(output, &it.effects)?;
                FLOAT.write(output, &it.probability)
            }
            ConsumeValue::Remove(it) => HOLDER_SET.write(output, it),
            ConsumeValue::ClearAll => Ok(()),
            ConsumeValue::TeleportRandomly(it) => FLOAT.write(output, it),
            ConsumeValue::PlaySound(it) => SOUND_EVENT.write(output, it),
        }
    }
}

pub(crate) const POTION_EFFECT: &Named<PotionEffectType> = {
    static IT: Named<PotionEffectType> = Named::new("PotionEffect.TYPE", PotionEffectType);
    &IT
};

pub(crate) const POTION_EFFECTS: &Named<Array<Of<PotionEffectType>>> = {
    static IT: Named<Array<Of<PotionEffectType>>> = Named::new("PotionEffect.ARRAY_TYPE", Array(Of(POTION_EFFECT)));
    &IT
};

pub(crate) const CONSUME_EFFECT: &Named<ConsumeEffectType> = {
    static IT: Named<ConsumeEffectType> = Named::new("ConsumeEffect.TYPE1_21_2", ConsumeEffectType);
    &IT
};

pub(crate) const CONSUME_EFFECTS: &Named<Array<Of<ConsumeEffectType>>> = {
    static IT: Named<Array<Of<ConsumeEffectType>>> = Named::new("ConsumeEffect.ARRAY_TYPE1_21_2", Array(Of(CONSUME_EFFECT)));
    &IT
};
