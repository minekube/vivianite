//! Particles, and what is known about them besides their type

use crate::data::Names;
use crate::item::{Item, ItemType};
use crate::types::{Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};
use std::sync::LazyLock;

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/Particle.java
#[derive(Debug, Clone)]
pub(crate) struct Particle {
    pub(crate) id: i32,
    pub(crate) argument: Argument,
}

#[derive(Debug, Clone)]
pub(crate) enum Argument {
    /// As it is written
    Bytes(Vec<u8>),
    BlockState(i32),
    Item(Item),
}

boxed!(Particle);

/// What follows the type of a particle
#[derive(Clone, Copy)]
pub(crate) enum Reader {
    BlockState,
    Item,
    /// Numbers that nobody looks at: so many bytes, then so many of variable length
    Numbers(usize, usize),
    /// Where a vibration goes and how long it takes. Since 1.20.3.
    Vibration,
}

use Reader::{BlockState, Numbers, Vibration};

/// By the id of the particle, `None` if nothing follows
pub(crate) type LazyReaders = LazyLock<Vec<Option<Reader>>>;

/// `fill26_2`, with what it takes over from 1.21.4 on
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ParticleType.java
pub(crate) static PARTICLES_26_2: &[(&str, Reader)] = &[
    ("item", Reader::Item),
    ("block", BlockState),
    ("block_marker", BlockState),
    ("dust_pillar", BlockState),
    ("falling_dust", BlockState),
    ("block_crumble", BlockState),
    ("dust", Numbers(8, 0)),                   // Color and scale
    ("dust_color_transition", Numbers(12, 0)), // Two colors and scale
    ("vibration", Vibration),
    ("sculk_charge", Numbers(4, 0)),  // Roll
    ("shriek", Numbers(0, 1)),        // Delay
    ("entity_effect", Numbers(4, 0)), // Color
    ("trail", Numbers(28, 1)),        // Target, color and duration
    ("tinted_leaves", Numbers(4, 0)), // Color
    ("dragon_breath", Numbers(4, 0)), // Power
    ("effect", Numbers(8, 0)),        // Color and power
    ("instant_effect", Numbers(8, 0)),
    ("flash", Numbers(4, 0)),       // Color
    ("geyser", Numbers(4, 0)),      // Blocks of water
    ("geyser_base", Numbers(8, 0)), // Blocks of water and impulse
    ("geyser_poof", Numbers(8, 0)),
    ("geyser_plume", Numbers(4, 0)),
];

pub(crate) static PARTICLES_26_4: &[(&str, Reader)] = &[
    ("current_down", Numbers(4, 0)),     // Radius
    ("bubble_column_up", Numbers(4, 0)), // Chance to pop
];

pub(crate) fn readers(names: &Names, lists: &[&[(&str, Reader)]]) -> Vec<Option<Reader>> {
    let mut readers = vec![None; names.len()];
    for (name, reader) in lists.iter().copied().flatten() {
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

fn copy_var_int(input: &mut Input<'_>, output: &mut Vec<u8>) -> Result<i32, Error> {
    let value = VarInt::get(input)?;
    VarInt::put(output, value);
    Ok(value)
}

impl Type for ParticleType {
    type Value = Particle;

    fn read(&self, input: &mut Input<'_>) -> Result<Particle, Error> {
        let id = VarInt::get(input)?;
        let reader = usize::try_from(id).ok().and_then(|it| self.readers.get(it).copied()).flatten();
        let mut bytes = Vec::new();
        let argument = match reader {
            None => Argument::Bytes(bytes),
            Some(BlockState) => Argument::BlockState(VarInt::get(input)?),
            Some(Reader::Item) => Argument::Item(input.nested(|it| self.item.read(it))?),
            Some(Numbers(fixed, variable)) => {
                bytes.extend_from_slice(input.take(fixed)?);
                for _ in 0..variable {
                    copy_var_int(input, &mut bytes)?;
                }
                Argument::Bytes(bytes)
            }
            Some(Vibration) => {
                match copy_var_int(input, &mut bytes)? {
                    0 => bytes.extend_from_slice(input.take(8)?), // Block
                    1 => {
                        copy_var_int(input, &mut bytes)?; // Entity
                        bytes.extend_from_slice(input.take(4)?); // Height
                    }
                    _ => {}
                }
                copy_var_int(input, &mut bytes)?; // Ticks
                Argument::Bytes(bytes)
            }
        };
        Ok(Particle { id, argument })
    }

    fn write(&self, output: &mut Vec<u8>, value: &Particle) -> Result<(), Error> {
        VarInt::put(output, value.id);
        match &value.argument {
            Argument::Bytes(bytes) => output.extend_from_slice(bytes),
            Argument::BlockState(id) => VarInt::put(output, *id),
            Argument::Item(item) => self.item.write(output, item)?,
        }
        Ok(())
    }
}

impl Particle {
    /// Adds a number behind the others
    pub(crate) fn add_float(&mut self, value: f32) -> Result<(), Error> {
        self.bytes()?.extend(value.to_be_bytes());
        Ok(())
    }

    /// Removes the first number, which is a `Float`
    pub(crate) fn remove_float(&mut self) -> Result<(), Error> {
        let bytes = self.bytes()?;
        if bytes.len() < 4 {
            return Err(ErrorKind::Malformed("a particle").into());
        }
        bytes.drain(..4);
        Ok(())
    }

    fn bytes(&mut self) -> Result<&mut Vec<u8>, Error> {
        if let Argument::Bytes(bytes) = &mut self.argument { Ok(bytes) } else { Err(ErrorKind::Malformed("a particle").into()) }
    }
}
