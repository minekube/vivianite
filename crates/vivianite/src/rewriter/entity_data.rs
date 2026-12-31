// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/EntityRewriter.java
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/EntityRewriterBase.java

use super::{Rules, item, text};
use crate::data::EntityType;
use crate::entity_data::{Data, EntityData, EntityDataType, Kind};
use crate::java::{self, Event, Others};
use crate::json::Json;
use crate::nbt::{Compound, Tag};
use crate::protocol::Registry;
use crate::text::convert::plain_to_json;
use crate::types::{DOUBLE, Named, VAR_INT};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};

pub(crate) fn register(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let (before, after) = item::types(rules)?;
        pass(rules, wrapper, context, &before.entity_data, &after.entity_data)
    });
}

pub(crate) fn register_between(
    registry: &mut Registry,
    rules: Rules,
    packet: PacketType,
    before: &'static Named<EntityDataType>,
    after: &'static Named<EntityDataType>,
) {
    registry.register(packet, move |wrapper, context| pass(rules, wrapper, context, before, after));
}

fn pass(
    rules: Rules,
    wrapper: &mut Wrapper<'_>,
    context: &mut Context<'_>,
    before: &'static Named<EntityDataType>,
    after: &'static Named<EntityDataType>,
) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let mut all = wrapper.read(before)?;
    rules.handle_entity(rules, context, entity, &mut all)?;
    wrapper.write(after, all);
    Ok(())
}

/// Stands where data were that a handler has in its hands, or that are left out
const NOTHING: EntityData = EntityData { index: -1, kind: 0, of: None, value: Data::BlockState(0) };

/// `handleEntityData`
pub(crate) fn handle(rules: Rules, context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>) -> Result<(), Error> {
    let of_type = context.entity(entity);
    let mut failed = None;
    let mut extra = Vec::new();
    let types = rules.entity_types();
    let mut kept = 0;
    let (before, after) = rules.version_types().unzip();
    for data in all.iter_mut().filter(|it| it.of.is_none()) {
        data.of = before;
    }
    for place in 0..all.len() {
        // Those that are left can be seen by a handler, also in the places where they are now
        let Some(mut data) = all.get_mut(place).map(|it| std::mem::replace(it, NOTHING)) else { break };
        let others = Others { extra_before: extra.len(), all };
        let mut event =
            Event { context, types, entity, of_type, data: &mut data, others, extra: &mut extra, is_cancelled: false, keeps_type: false };
        let is_kept = match rules.handle_entity_data(&mut event) {
            Ok(()) => !event.is_cancelled,
            Err(error) => {
                // Java leaves out what makes trouble
                if matches!(error.kind(), ErrorKind::NotPorted(_)) {
                    failed = Some(error);
                }
                false
            }
        };
        let keeps_type = event.keeps_type;
        if let Some(it) = all.get_mut(kept).filter(|_| is_kept) {
            // One that the version after doesn't have stays what it was before
            let is_known = after.is_none_or(|it| usize::try_from(data.kind).is_ok_and(|kind| kind < it.entity_data.kinds.len()));
            if !keeps_type && is_known {
                data.of = None;
            }
            *it = data;
            kept += 1;
        }
    }
    all.truncate(kept);
    all.append(&mut extra);
    failed.map_or(Ok(()), Err)?;
    if let Some(of_type) = of_type {
        let is_first = !context.mark_sent(entity);
        if let Some(it) = replacement(rules, of_type) {
            it.apply(rules, all, is_first);
            if let Some(spawn) = it.spawn.filter(|_| is_first) {
                spawn(context, all)?;
            }
        }
    }
    Ok(())
}

/// Whether an entity is small, and so has another size than the client thinks
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/EntityScaleData.java
struct IsBaby(bool);

/// Makes the babies of an entity small that the client doesn't know as babies
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/EntityScaleHelper.java
pub(crate) fn scale_baby(rules: Rules, event: &mut Event<'_, '_>, packet: PacketType, scale: f32) -> Result<(), Error> {
    if event.of_type.is_none() {
        return Ok(());
    }
    let is_baby = java::data::<bool>(&event.data.value)?;
    let context = &mut *event.context;
    if context.note::<IsBaby>(event.entity).is_some_and(|it| it.0) == is_baby {
        return Ok(());
    }
    context.set_note(event.entity, IsBaby(is_baby));

    let attributes = rules.data().attributes.as_ref();
    let mut id = java::mapped_id_of(attributes, "scale")?;
    if id == -1 {
        id = java::mapped_id_of(attributes, "generic.scale")?;
        java::check(id != -1)?;
    }
    let mut attribute = Wrapper::new(packet);
    attribute.write(VAR_INT, event.entity);
    attribute.write(VAR_INT, 1);
    attribute.write(VAR_INT, id);
    attribute.write(DOUBLE, f64::from(if is_baby { scale } else { 1.0 }));
    attribute.write(VAR_INT, 0); // Modifiers
    context.send(attribute)
}

/// Another entity that stands for one that the client doesn't know, `EntityReplacement`
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityReplacement.java
pub(crate) struct Replacement {
    pub(crate) of: EntityType,
    pub(crate) by: EntityType,
    pub(crate) name: Option<Name>,
    pub(crate) spawn: Option<Spawn>,
}

/// `EntityReplacement.ComponentType`, with its name
#[derive(Clone, Copy)]
pub(crate) enum Name {
    /// How its text is called in the resources of ViaBackwards comes first
    Tag(&'static str, &'static str),
    Json(&'static str),
    #[allow(dead_code)] // Only versions before 1.13 have these
    Plain(&'static str),
}

impl Name {
    fn data(self) -> Data {
        match self {
            Name::Tag(key, fallback) => {
                let mut name = Compound::new();
                name.put("color", Tag::String("white".into()));
                name.put("translate", Tag::String(key.into()));
                name.put("fallback", Tag::String(fallback.into()));
                name.put("italic", Tag::Byte(0));
                Data::Text(Some(Tag::Compound(name)))
            }
            Name::Json(name) => Data::Json(Some(plain_to_json(name))),
            Name::Plain(name) => java::DataValue::into_data(name.to_owned()),
        }
    }
}

/// `isEmptyDisplayName`
fn is_empty_name(data: &Data) -> bool {
    match data {
        Data::Text(None) | Data::Json(None | Some(Json::Null)) => true,
        Data::Json(Some(Json::Text(text))) => text.as_bytes().is_empty(),
        Data::Bytes(Kind::String, bytes) => bytes.as_slice() == [0],
        _ => false,
    }
}

/// `EntityReplacement.EntityDataCreator`: what the entity has besides when it comes into the world
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/WrappedEntityData.java
pub(crate) type Spawn = fn(&mut Context<'_>, &mut Vec<EntityData>) -> Result<(), Error>;

/// `entityDataForType`
pub(crate) fn replacement(rules: Rules, of: EntityType) -> Option<&'static Replacement> {
    rules.entity_replacements().iter().find(|it| it.of == of)
}

/// Where the name of an entity is, and whether it can be seen
const NAME: i32 = 2;
const IS_NAME_VISIBLE: i32 = 3;
/// The same type in all versions
const BYTE: i32 = 0;

impl Replacement {
    /// `defaultData().createData(..)`, for one that has them
    pub(crate) fn create_data(&self, context: &mut Context<'_>, all: &mut Vec<EntityData>) -> Result<(), Error> {
        self.spawn.map_or(Ok(()), |it| it(context, all))
    }

    /// `replacementId`, as the client knows it
    pub(crate) fn id(&self, rules: Rules) -> i32 {
        rules.new_entity(rules.entity_types().id(self.by))
    }

    /// The client shows the name of what the entity really is, if it has none itself
    fn apply(&self, rules: Rules, all: &mut Vec<EntityData>, is_first: bool) {
        // Later Java looks at the data instead of their value, which are never empty
        let Some(name) = self.name.filter(|_| is_first) else { return };
        let (kind, visible) = rules.entity_name_types();
        match all.iter_mut().find(|it| it.index == NAME) {
            None => all.push(EntityData { index: NAME, kind, of: None, value: name.data() }),
            Some(it) if is_empty_name(&it.value) => it.value = name.data(),
            Some(_) => return,
        }
        all.retain(|it| it.index != IS_NAME_VISIBLE);
        // `getDisplayVisibilityDataValue`: 1.8 has a byte for it
        let of = if visible == BYTE { Kind::Fixed(1) } else { Kind::Boolean };
        all.push(EntityData { index: IS_NAME_VISIBLE, kind: visible, of: None, value: Data::Bytes(of, vec![1]) });
    }
}

/// `EntityDataFilter.DataTypeMapper`. What the client doesn't know is left as it is for the filters after this one, unless nobody knows the
/// entity either.
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/entitydata/EntityDataFilter.java
pub(crate) fn map_type(rules: Rules, event: &mut Event<'_, '_>, added: &[i32], removed: &[i32], skipped: &[i32]) -> Result<(), Error> {
    let old = event.data.kind;
    if skipped.contains(&old) || removed.contains(&old) {
        if event.of_type.is_none() {
            event.cancel();
        }
        event.keeps_type = true;
        return Ok(());
    }
    // Java begins with the highest removed one and with the lowest added one, and so do the lists
    let new = removed.iter().fold(old, |it, removed| if it > *removed { it - 1 } else { it });
    let new = added.iter().fold(new, |it, added| if it >= *added { it + 1 } else { it });
    // It can still have the type of a version before this one, which is another one here
    set_kind(rules, event.data, new)
}

/// `EntityData.setDataType` with one of the types after the step
pub(crate) fn set_kind(rules: Rules, data: &mut EntityData, new: i32) -> Result<(), Error> {
    let kind = usize::try_from(new).ok().and_then(|it| item::types(rules).ok()?.1.entity_data.kinds.get(it));
    if !kind.is_some_and(|it| it.fits(&data.value)) {
        java::check(kind.is_some() && java::is_nothing(&data.value))?;
        java::set_nothing(data);
    }
    data.kind = new;
    Ok(())
}

/// A new one with the value of another one and one of the types after the step
pub(crate) fn like(rules: Rules, index: i32, kind: i32, other: &EntityData) -> Result<EntityData, Error> {
    let mut data = EntityData { index, kind, of: None, value: other.value.clone() };
    set_kind(rules, &mut data, kind)?;
    Ok(data)
}

/// `byId` of the types after the step
pub(crate) fn known_kind(rules: Rules, kind: i32) -> Result<i32, Error> {
    let kinds = &item::types(rules)?.1.entity_data.kinds;
    java::check(usize::try_from(kind).is_ok_and(|it| it < kinds.len()))?;
    Ok(kind)
}

/// The types that `registerEntityDataTypeHandler` is given, in the order in which it asks for them
pub(crate) struct Changing {
    pub(crate) item: Option<i32>,
    pub(crate) block_state: Option<i32>,
    pub(crate) optional_block_state: Option<i32>,
    pub(crate) particle: Option<i32>,
    pub(crate) particles: Option<i32>,
    pub(crate) text: Option<i32>,
    pub(crate) optional_text: Option<i32>,
}

/// `registerEntityDataTypeHandler`
pub(crate) fn change(rules: Rules, event: &mut Event<'_, '_>, types: &Changing) -> Result<(), Error> {
    // The type of the version before is another one, even with the same number
    if event.keeps_type {
        return Ok(());
    }
    let kind = Some(event.data.kind);
    let context = &mut *event.context;
    // A step before this one can have written a number of its own there
    if kind == types.block_state || kind == types.optional_block_state {
        let id = java::data_number(&event.data.value)?.ok_or(java::NULL)?;
        if id != 0 || kind == types.block_state {
            java::set_number(event.data, Some(rules.new_block_state(id)))?;
        }
        return Ok(());
    }
    match &mut event.data.value {
        Data::Item(item) if kind == types.item => item::to_client(rules, context, item, false),
        Data::Particle(particle) if kind == types.particle => rules.rewrite_particle(rules, context, particle),
        Data::Particles(particles) if kind == types.particles => {
            particles.iter_mut().try_for_each(|it| rules.rewrite_particle(rules, context, it))
        }
        Data::Text(text) if kind == types.text || kind == types.optional_text => text::process(rules, context, text.as_mut()),
        Data::Json(text) if kind == types.text || kind == types.optional_text => text::process_text(rules, context, text.as_mut()),
        // Nothing, which had a type that this version doesn't have
        _ if kind == types.particle || kind == types.particles => Err(java::NULL.into()),
        _ => Ok(()),
    }
}
