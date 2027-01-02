use crate::data::tables;
use crate::generated::v1_18_2_to_1_19::RULES;
use crate::java::{self, NULL, Tags};
use crate::nbt::{Compound, Tag};
use crate::packets::clientbound_play_1_19::SET_DISPLAY_CHAT_PREVIEW;
use crate::queued::Packed;
use crate::rewriter;
use crate::types::{BOOLEAN, BYTE, INT, LONG, NAMED_COMPOUND_TAG, OPTIONAL_GLOBAL_POSITION, STRING, STRING_ARRAY, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};

/// All dimensions that the server has told about, in the order in which Java goes through them
// Instead of: DimensionRegistryStorage #b3fda856
#[derive(Debug, Clone, Default)]
pub(crate) struct DimensionRegistryStorage {
    dimensions: Vec<(Packed, String)>,
}

impl DimensionRegistryStorage {
    /// Vanilla has 4
    const MAX: usize = 1024;

    /// Two that are the same are one, with the name of the last
    fn of(all: Vec<(Compound, String)>) -> Result<Self, Error> {
        if all.len() > Self::MAX {
            return Err(ErrorKind::Limit("dimensions").into());
        }
        let mut table = all.len().next_power_of_two();
        let mut known = Vec::<(u32, Compound, String)>::new();
        for (dimension, name) in all {
            let hash = hash(&dimension);
            match known.iter_mut().find(|it| it.0 == hash && it.1 == dimension) {
                Some(it) => it.2 = name,
                None => known.push((hash, dimension, name)),
            }
            if known.len() * 4 > table * 3 {
                table *= 2;
            }
        }
        known.sort_by_key(|it| (it.0 ^ it.0 >> 16) as usize & (table - 1));
        let dimensions = known.into_iter().map(|(_, dimension, name)| Ok((Packed::new(dimension)?, name))).collect::<Result<_, Error>>()?;
        Ok(Self { dimensions })
    }

    /// The one that is the same, or else the first of those that have the most in common with it
    fn key(&self, wanted: &Compound) -> Result<Option<&str>, Error> {
        let mut nearest = None;
        for (dimension, name) in &self.dimensions {
            let dimension = dimension.tag()?;
            if dimension == *wanted {
                return Ok(Some(name));
            }
            let is_common = |key: &str| wanted.get(key).is_some_and(|it| dimension.get(key) == Some(it));
            if !is_common("min_y") || !is_common("height") {
                continue;
            }
            let common = wanted.iter().filter(|(key, it)| dimension.iter().any(|(other, tag)| other == *key && tag == *it)).count();
            if nearest.is_none_or(|(most, _)| common > most) {
                nearest = Some((common, name.as_str()));
            }
        }
        Ok(nearest.map(|it| it.1))
    }
}

/// `hashCode`. The one of a list is another one each time that Java runs, and no dimension has one.
fn hash(tag: &Compound) -> u32 {
    fn of_all(all: impl Iterator<Item = u32>, start: u32) -> u32 {
        all.fold(start, |hash, it| hash.wrapping_mul(31).wrapping_add(it))
    }
    let of_long = |it: i64| java::Hash::hash(&it);
    let of_tag = |tag: &Tag| match tag {
        Tag::Byte(it) => i32::from(*it).cast_unsigned(),
        Tag::Short(it) => i32::from(*it).cast_unsigned(),
        Tag::Int(it) => it.cast_unsigned(),
        Tag::Long(it) => of_long(*it),
        Tag::Float(it) => it.to_bits(),
        Tag::Double(it) => of_long(it.to_bits().cast_signed()),
        Tag::String(it) => of_all(it.units().map(u32::from), 0),
        Tag::ByteArray(all) => of_all(all.iter().map(|it| i32::from(*it).cast_unsigned()), 1),
        Tag::IntArray(all) => of_all(all.iter().map(|it| it.cast_unsigned()), 1),
        Tag::LongArray(all) => of_all(all.iter().map(|it| of_long(*it)), 1),
        Tag::List(_) => 0,
        Tag::Compound(it) => hash(it),
    };
    tag.iter().map(|(key, it)| of_all(key.units().map(u32::from), 0) ^ of_tag(it)).fold(0, u32::wrapping_add)
}

/// The values here don't matter
fn add_monster_spawns(dimension: &mut Compound) {
    dimension.put("monster_spawn_block_light_limit", Tag::Int(0));
    dimension.put("monster_spawn_light_level", Tag::Int(11));
}

// Instead of: EntityPacketRewriter1_19.writeDimensionKey/2 #7be16130
pub(crate) fn write_key(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut dimension = wrapper.read(NAMED_COMPOUND_TAG)?.ok_or(NULL)?;
    add_monster_spawns(&mut dimension);
    let known = context.storage::<DimensionRegistryStorage>()?;
    let key = known.key(&dimension)?.ok_or(ErrorKind::Malformed("a dimension"))?;
    wrapper.write(STRING, key.into());
    Ok(())
}

// Instead of: EntityPacketRewriter1_19.registerPackets/0 LOGIN #13f331b2
pub(crate) fn login(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let player = *wrapper.passthrough(INT)?;
    wrapper.passthrough(BOOLEAN)?; // Hardcore
    wrapper.passthrough(BYTE)?; // Gamemode, and the one before
    wrapper.passthrough(BYTE)?;
    wrapper.passthrough(STRING_ARRAY)?;
    let registry = wrapper.passthrough(NAMED_COMPOUND_TAG)?.as_mut().ok_or(NULL)?;
    registry.put("minecraft:chat_type", Tag::Compound(java::file(tables::CHAT_REGISTRY_1_19)?.ok_or(NULL)?));
    let mut dimensions = Vec::new();
    let all = rewriter::nbt::entries(registry, "dimension_type").ok_or(NULL)?;
    for dimension in java::compounds_mut(all) {
        let name = dimension.text("name").ok_or(NULL)?;
        let Some(Tag::Compound(element)) = dimension.get_mut("element") else { return Err(NULL.into()) };
        add_monster_spawns(element);
        dimensions.push((element.clone(), name));
    }
    rewriter::entity::cache_dimensions(context, registry)?;
    rewriter::entity::track_biomes(context, registry)?;
    *context.storage()? = DimensionRegistryStorage::of(dimensions)?;
    write_key(wrapper, context)?;
    wrapper.passthrough(STRING)?;
    wrapper.passthrough(LONG)?; // Seed
    for _ in 0..3 {
        wrapper.passthrough(VAR_INT)?; // The most players, and how far they see
    }
    for _ in 0..4 {
        wrapper.passthrough(BOOLEAN)?;
    }
    wrapper.write(OPTIONAL_GLOBAL_POSITION, None); // Where the player died
    rewriter::entity::track_player(context, RULES, player)?;
    let (dimension, world) = (wrapper.get(STRING, 0)?.clone(), wrapper.get(STRING, 1)?.clone());
    rewriter::entity::track_world_named(context, RULES, &dimension, &world)?;
    let mut preview = Wrapper::new(SET_DISPLAY_CHAT_PREVIEW);
    preview.write(BOOLEAN, false);
    wrapper.add_follower(context.step, preview);
    Ok(())
}
