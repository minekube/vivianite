//! Particles, and what is known about them besides their type

use crate::data::Names;
use crate::item::{Item, ItemFormat, ItemType};
use crate::key::strip_minecraft_namespace;
use crate::types::{BLOCK_POSITION1_14, BlockPosition, STRING, Type, VarInt};
use crate::value::boxed;
use crate::version_types::old_item;
use crate::{Error, ErrorKind, Input};
use std::sync::LazyLock;

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/Particle.java
#[derive(Debug, Clone)]
pub(crate) struct Particle {
    pub(crate) id: i32,
    pub(crate) arguments: Vec<Argument>,
}

/// `ParticleData`: a value with the type that it is written with
#[derive(Debug, Clone)]
pub(crate) enum Argument {
    VarInt(i32),
    Int(i32),
    Float(f32),
    Double(f64),
    Text(String),
    Position(BlockPosition),
    Item(Item),
    /// As it was before 1.20.2, which stays for all versions that it goes through
    OldItem(Item, ItemFormat),
}

const NO_ARGUMENT: ErrorKind = ErrorKind::Malformed("the argument of a particle");

#[allow(dead_code)] // Steps that aren't generated yet ask for the rest
impl Argument {
    fn of_item(item: Item, format: ItemFormat) -> Self {
        if matches!(format, ItemFormat::NamedTagged | ItemFormat::Numbered) {
            Argument::OldItem(item, format)
        } else {
            Argument::Item(item)
        }
    }

    pub(crate) fn int(&self) -> Result<i32, Error> {
        if let Argument::VarInt(it) | Argument::Int(it) = self { Ok(*it) } else { Err(NO_ARGUMENT.into()) }
    }

    pub(crate) fn int_mut(&mut self) -> Result<&mut i32, Error> {
        if let Argument::VarInt(it) | Argument::Int(it) = self { Ok(it) } else { Err(NO_ARGUMENT.into()) }
    }

    pub(crate) fn float(&self) -> Result<f32, Error> {
        if let Argument::Float(it) = self { Ok(*it) } else { Err(NO_ARGUMENT.into()) }
    }

    pub(crate) fn float_mut(&mut self) -> Result<&mut f32, Error> {
        if let Argument::Float(it) = self { Ok(it) } else { Err(NO_ARGUMENT.into()) }
    }

    pub(crate) fn text(&self) -> Result<&str, Error> {
        if let Argument::Text(it) = self { Ok(it) } else { Err(NO_ARGUMENT.into()) }
    }

    pub(crate) fn item_mut(&mut self) -> Result<&mut Item, Error> {
        if let Argument::Item(it) | Argument::OldItem(it, _) = self { Ok(it) } else { Err(NO_ARGUMENT.into()) }
    }

    /// An item that is written as another version does it
    pub(crate) fn set_item_format(&mut self, format: ItemFormat) {
        if let Argument::Item(it) | Argument::OldItem(it, _) = self {
            *self = Argument::of_item(std::mem::take(it), format);
        }
    }
}

#[allow(dead_code)] // Steps that aren't generated yet ask for the rest
impl Particle {
    pub(crate) fn new(id: i32) -> Self {
        Self { id, arguments: Vec::new() }
    }

    pub(crate) fn add(&mut self, argument: Argument) {
        self.arguments.push(argument);
    }

    pub(crate) fn insert(&mut self, index: i32, argument: Argument) -> Result<(), Error> {
        let index = usize::try_from(index).ok().filter(|it| *it <= self.arguments.len()).ok_or(NO_ARGUMENT)?;
        self.arguments.insert(index, argument);
        Ok(())
    }

    pub(crate) fn argument(&mut self, index: i32) -> Result<&mut Argument, Error> {
        usize::try_from(index).ok().and_then(|it| self.arguments.get_mut(it)).ok_or_else(|| NO_ARGUMENT.into())
    }

    pub(crate) fn remove(&mut self, index: i32) -> Result<Argument, Error> {
        let index = usize::try_from(index).ok().filter(|it| *it < self.arguments.len()).ok_or(NO_ARGUMENT)?;
        Ok(self.arguments.remove(index))
    }
}

boxed!(Particle);

/// What follows the type of a particle
#[derive(Clone, Copy)]
pub(crate) enum Reader {
    BlockState,
    Item,
    Values(&'static [Kind]),
    /// Where a vibration goes and how long it takes
    Vibration(VibrationFormat),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum VibrationFormat {
    /// Has where it comes from too
    V1_17,
    /// An entity has a height
    V1_19,
    /// With numbers for the kinds of targets
    V1_20_3,
}

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    VarInt,
    Int,
    Float,
    Double,
}

use Kind::{Double, Float, Int};
use Reader::{BlockState, Values, Vibration};

/// By the id of the particle, `None` if nothing follows
pub(crate) type LazyReaders = LazyLock<Vec<Option<Reader>>>;

type List = &'static [(&'static str, Reader)];

const DUST: Reader = Values(&[Float, Float, Float, Float]); // Color and scale
const DUST_1_21_2: Reader = Values(&[Int, Float]);
const DUST_TRANSITION: Reader = Values(&[Float, Float, Float, Float, Float, Float, Float]); // Color, scale and color
const DUST_TRANSITION_1_21_2: Reader = Values(&[Int, Int, Float]); // Two colors and scale
const FLOAT: Reader = Values(&[Float]);
const COLOR: Reader = Values(&[Int]);
const SPELL: Reader = Values(&[Int, Float]); // Color and power
const GEYSER: Reader = Values(&[Int]); // Blocks of water
const GEYSER_BASE: Reader = Values(&[Int, Float]); // Blocks of water and impulse

// Each list is what a version has more than the one before it, or in another way. The last one counts.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ParticleType.java
/// Falling dust is read like dust, although it has the state of a block
pub(crate) static PARTICLES_1_13: List = &[("item", Reader::Item), ("block", BlockState), ("dust", DUST), ("falling_dust", DUST)];
pub(crate) static PARTICLES_1_13_2: List = &[("item", Reader::Item), ("block", BlockState), ("dust", DUST), ("falling_dust", BlockState)];
pub(crate) static PARTICLES_1_17: List = &[("dust_color_transition", DUST_TRANSITION), ("vibration", Vibration(VibrationFormat::V1_17))];
pub(crate) static PARTICLES_1_18: List = &[("block_marker", BlockState)];
pub(crate) static PARTICLES_1_19: List = &[
    ("vibration", Vibration(VibrationFormat::V1_19)),
    ("sculk_charge", FLOAT),             // Roll
    ("shriek", Values(&[Kind::VarInt])), // Delay
];
pub(crate) static PARTICLES_1_20_3: List = &[("vibration", Vibration(VibrationFormat::V1_20_3))];
pub(crate) static PARTICLES_1_20_5: List = &[("dust_pillar", BlockState), ("entity_effect", COLOR)];
pub(crate) static PARTICLES_1_21_2: List = &[
    ("block_crumble", BlockState),
    ("dust", DUST_1_21_2),
    ("dust_color_transition", DUST_TRANSITION_1_21_2),
    ("trail", Values(&[Double, Double, Double, Int])), // Target and color
];
pub(crate) static PARTICLES_1_21_4: List = &[("trail", Values(&[Double, Double, Double, Int, Kind::VarInt]))]; // With its duration
pub(crate) static PARTICLES_1_21_5: List = &[("tinted_leaves", COLOR)];
pub(crate) static PARTICLES_1_21_9: List = &[("dragon_breath", FLOAT), ("effect", SPELL), ("instant_effect", SPELL), ("flash", COLOR)];
pub(crate) static PARTICLES_26_2: List =
    &[("geyser", GEYSER), ("geyser_base", GEYSER_BASE), ("geyser_poof", GEYSER_BASE), ("geyser_plume", GEYSER)];
pub(crate) static PARTICLES_26_4: List = &[("current_down", FLOAT), ("bubble_column_up", FLOAT)]; // Radius, chance to pop

/// From the oldest version on. A version has as many of them as there are up to its own.
pub(crate) static PARTICLES: [List; 13] = [
    PARTICLES_1_13,
    PARTICLES_1_13_2,
    PARTICLES_1_17,
    PARTICLES_1_18,
    PARTICLES_1_19,
    PARTICLES_1_20_3,
    PARTICLES_1_20_5,
    PARTICLES_1_21_2,
    PARTICLES_1_21_4,
    PARTICLES_1_21_5,
    PARTICLES_1_21_9,
    PARTICLES_26_2,
    PARTICLES_26_4,
];

/// Up to the list `last`
pub(crate) fn readers(names: &Names, last: List) -> Vec<Option<Reader>> {
    let mut readers = vec![None; names.len()];
    let count = PARTICLES.iter().position(|it| std::ptr::eq(*it, last)).map_or(0, |it| it + 1);
    for (name, reader) in PARTICLES.iter().take(count).copied().flatten() {
        if let Some(place) = names.id(name).and_then(|it| readers.get_mut(usize::try_from(it).ok()?)) {
            *place = Some(*reader);
        }
    }
    readers
}

#[derive(Clone, Copy)]
pub(crate) struct ParticleType {
    pub(crate) item: ItemType,
    pub(crate) readers: &'static LazyReaders,
}

impl Type for ParticleType {
    type Value = Particle;

    fn read(&self, input: &mut Input<'_>) -> Result<Particle, Error> {
        let mut particle = Particle::new(VarInt::get(input)?);
        let reader = usize::try_from(particle.id).ok().and_then(|it| self.readers.get(it).copied()).flatten();
        match reader {
            None => {}
            Some(BlockState) => particle.add(Argument::VarInt(VarInt::get(input)?)),
            Some(Reader::Item) => {
                let item = input.nested(|it| self.item.read(it))?;
                particle.add(Argument::of_item(item, self.item.0));
            }
            Some(Values(kinds)) => {
                particle.arguments.reserve_exact(kinds.len());
                for kind in kinds {
                    particle.add(match kind {
                        Kind::VarInt => Argument::VarInt(VarInt::get(input)?),
                        Int => Argument::Int(input.i32()?),
                        Float => Argument::Float(input.f32()?),
                        Double => Argument::Double(input.f64()?),
                    });
                }
            }
            Some(Vibration(format)) => {
                if format == VibrationFormat::V1_17 {
                    particle.add(Argument::Position(BLOCK_POSITION1_14.read(input)?));
                }
                let target = if format == VibrationFormat::V1_20_3 {
                    let target = VarInt::get(input)?;
                    particle.add(Argument::VarInt(target));
                    target
                } else {
                    let target = STRING.read(input)?;
                    let kind = match strip_minecraft_namespace(&target) {
                        "block" => 0,
                        "entity" => 1,
                        _ => -1,
                    };
                    particle.add(Argument::Text(target));
                    kind
                };
                match target {
                    0 => particle.add(Argument::Position(BLOCK_POSITION1_14.read(input)?)),
                    1 => {
                        particle.add(Argument::VarInt(VarInt::get(input)?)); // Entity
                        if format != VibrationFormat::V1_17 {
                            particle.add(Argument::Float(input.f32()?)); // Height
                        }
                    }
                    _ => {}
                }
                particle.add(Argument::VarInt(VarInt::get(input)?)); // Ticks
            }
        }
        Ok(particle)
    }

    fn write(&self, output: &mut Vec<u8>, value: &Particle) -> Result<(), Error> {
        VarInt::put(output, value.id);
        for argument in &value.arguments {
            match argument {
                Argument::VarInt(it) => VarInt::put(output, *it),
                Argument::Int(it) => output.extend(it.to_be_bytes()),
                Argument::Float(it) => output.extend(it.to_be_bytes()),
                Argument::Double(it) => output.extend(it.to_be_bytes()),
                Argument::Text(it) => STRING.write(output, it)?,
                Argument::Position(it) => BLOCK_POSITION1_14.write(output, it)?,
                // One without a name in its tag comes from a newer version, and stays so
                Argument::Item(it) if self.item.0 == ItemFormat::NamedTagged => {
                    ItemType(ItemFormat::Tagged, self.item.1).write(output, it)?
                }
                Argument::Item(it) => self.item.write(output, it)?,
                Argument::OldItem(it, format) => old_item(*format).write(output, it)?,
            }
        }
        Ok(())
    }
}
