// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/EntityRewriter.java
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/EntityRewriterBase.java

use super::{Rules, item, text};
use crate::data::EntityType;
use crate::entity_data::{Data, EntityData};
use crate::protocol::Registry;
use crate::types::VAR_INT;
use crate::{Context, Error, ErrorKind, PacketType};

pub(crate) fn register(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let entity = *wrapper.passthrough(VAR_INT)?;
        let (before, after) = item::types(rules)?;
        let mut all = wrapper.read(&before.entity_data)?;
        handle(rules, context, entity, &mut all)?;
        wrapper.write(&after.entity_data, all);
        Ok(())
    });
}

/// `handleEntityData`
fn handle(rules: Rules, context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>) -> Result<(), Error> {
    let of_type = context.entity(entity);
    let mut failed = None;
    all.retain_mut(|data| match rules.handle_entity_data(rules, context, of_type, data) {
        Ok(is_kept) => is_kept,
        Err(error) => {
            // Java leaves out what makes trouble
            if matches!(error.kind(), ErrorKind::NotPorted(_)) {
                failed = Some(error);
            }
            false
        }
    });
    failed.map_or(Ok(()), Err)
}

/// `registerEntityDataTypeHandler`
pub(crate) fn change(rules: Rules, context: &mut Context<'_>, data: &mut EntityData) -> Result<(), Error> {
    match &mut data.value {
        Data::Bytes(_) | Data::OptionalBlockState(0) => Ok(()),
        Data::Item(item) => item::to_client(rules, context, item, false),
        Data::BlockState(id) | Data::OptionalBlockState(id) => {
            *id = rules.new_block_state(*id);
            Ok(())
        }
        Data::Particle(particle) => rules.rewrite_particle(rules, context, particle),
        Data::Particles(particles) => particles.iter_mut().try_for_each(|it| rules.rewrite_particle(rules, context, it)),
        Data::Text(text) => text::process(rules, text.as_mut()),
    }
}

/// `filter().type(..).addIndex(..)`
pub(crate) fn add_index(rules: Rules, of_type: Option<EntityType>, name: &str, data: &mut EntityData, index: i32) {
    if is_a(rules, of_type, name) && data.index >= index {
        data.index += 1;
    }
}

/// `filter().type(..).removeIndex(..)`. `false` if it was this one.
pub(crate) fn remove_index(rules: Rules, of_type: Option<EntityType>, name: &str, data: &mut EntityData, index: i32) -> bool {
    if is_a(rules, of_type, name) {
        if data.index == index {
            return false;
        }
        if data.index > index {
            data.index -= 1;
        }
    }
    true
}

/// Whether it is of this type or one of its family. The name is that of the constant in Java.
fn is_a(rules: Rules, of_type: Option<EntityType>, name: &str) -> bool {
    let types = rules.entity_types();
    of_type.zip(types.named(name)).is_some_and(|(it, parent)| types.is_or_has_parent(it, parent))
}
