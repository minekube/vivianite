use crate::by_hand::v1_20_5_to_1_21::paintings::PAINTINGS;
use crate::generated::v1_21_to_1_20_5::RULES;
use crate::java::{NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::Tag;
use crate::rewriter::registry::track_dimensions;
use crate::types::{REGISTRY_ENTRY_ARRAY, RegistryEntry, STRING};
use crate::{Context, Error, Wrapper};

/// What the registries of the server say. Without one of them Java fails where it needs it.
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21to1_20_5/storage/EnchantmentsPaintingsStorage.java
#[derive(Default)]
pub(crate) struct EnchantmentsPaintingsStorage {
    enchantments: Option<Box<[Enchantment]>>,
    /// For each painting the one that the client shows
    paintings: Option<Box<[i32]>>,
    songs: Option<Box<[i32]>>,
}

struct Enchantment {
    name: Box<str>,
    description: Option<Tag>,
    max_level: i32,
}

impl EnchantmentsPaintingsStorage {
    /// `enchantments().idToKey(int)`
    pub(crate) fn enchantment_name(&self, id: i32) -> Result<Option<&str>, Error> {
        Ok(at(&self.enchantments, id)?.map(|it| &*it.name))
    }

    /// `enchantments().keyToId(String)`
    pub(crate) fn enchantment_id(&self, name: &str) -> Result<i32, Error> {
        let place = self.enchantments.as_ref().ok_or(NULL)?.iter().rposition(|it| &*it.name == name);
        Ok(place.map_or(-1, |it| it as i32))
    }

    /// Nobody gets to know what the first one is called, as in Java
    pub(crate) fn enchantment_description(&self, id: i32) -> Result<Option<&Tag>, Error> {
        Ok(at(&self.enchantments, id)?.filter(|_| id > 0).and_then(|it| it.description.as_ref()))
    }

    pub(crate) fn enchantment_max_level(&self, id: i32) -> Result<i32, Error> {
        Ok(at(&self.enchantments, id)?.filter(|_| id > 0).map_or(-1, |it| it.max_level))
    }
}

fn at<T>(all: &Option<Box<[T]>>, id: i32) -> Result<Option<&T>, Error> {
    let all = all.as_ref().ok_or(NULL)?;
    Ok(usize::try_from(id).ok().and_then(|it| all.get(it)))
}

// Instead of: EnchantmentsPaintingsStorage.jubeboxSongToItem/1 #4b24f5a9
pub(crate) fn song_to_item(context: &mut Context<'_>, id: i32) -> Result<i32, Error> {
    Ok(at(&context.storage::<EnchantmentsPaintingsStorage>()?.songs, id)?.copied().unwrap_or(-1))
}

// Instead of: EnchantmentsPaintingsStorage.mappedPainting/1 #a987a804
pub(crate) fn mapped_painting(context: &mut Context<'_>, id: i32) -> Result<i32, Error> {
    Ok(at(&context.storage::<EnchantmentsPaintingsStorage>()?.paintings, id)?.copied().unwrap_or(0))
}

// Instead of: EnchantmentsPaintingsStorage.mappedDefaultPainting/0 #741ef684
pub(crate) fn default_painting(context: &mut Context<'_>) -> Result<i32, Error> {
    mapped_painting(context, 0)
}

// Instead of: EntityPacketRewriter1_21.oldPaintings/0 #5bc01173
fn painting_named(name: &str) -> Option<usize> {
    PAINTINGS.iter().position(|it| it.2 == name)
}

/// One with this name, or else one that is as large
// Instead of: EntityPacketRewriter1_21.paintingMappingsForEntries/1 #b13b83e5
fn painting(entry: &RegistryEntry) -> Result<i32, Error> {
    let mut place = painting_named(strip_minecraft_namespace(&entry.key));
    if place.is_none()
        && let Some(tag) = &entry.tag
    {
        let tag = tag.as_compound().ok_or(NULL)?;
        place = PAINTINGS.iter().position(|it| (it.0, it.1) == (tag.int("width"), tag.int("height")));
    }
    Ok(place.unwrap_or(0) as i32)
}

// Instead of: EntityPacketRewriter1_21.registerPackets/0 REGISTRY_DATA #c2a2dcb6
pub(crate) fn registry_data(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let name = strip_minecraft_namespace(wrapper.passthrough(STRING)?).to_owned();
    let entries = wrapper.passthrough(REGISTRY_ENTRY_ARRAY)?;
    match &*name {
        "painting_variant" => {
            let all = entries.iter().map(painting).collect::<Result<_, _>>()?;
            context.storage::<EnchantmentsPaintingsStorage>()?.paintings = Some(all);
        }
        "enchantment" => {
            let enchantment = |it: &RegistryEntry| {
                let tag = it.tag.as_ref().and_then(Tag::as_compound);
                Enchantment {
                    name: strip_minecraft_namespace(&it.key).into(),
                    description: tag.and_then(|it| it.get("description")).cloned(),
                    max_level: tag.map_or(0, |it| it.int("max_level")),
                }
            };
            let all = entries.iter().map(enchantment).collect();
            context.storage::<EnchantmentsPaintingsStorage>()?.enchantments = Some(all);
        }
        "jukebox_song" => {
            let items = RULES.data().items.as_ref().ok_or(NULL)?;
            let song = |it: &RegistryEntry| items.mapped_id(&format!("music_disc_{}", strip_minecraft_namespace(&it.key))).unwrap_or(-1);
            let all = entries.iter().map(song).collect();
            context.storage::<EnchantmentsPaintingsStorage>()?.songs = Some(all);
        }
        _ => return track_dimensions(context, &name, entries),
    }
    wrapper.cancel();
    Ok(())
}
