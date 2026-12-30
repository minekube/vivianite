//! What the predicates of blocks are since they can ask for components

use crate::Error;
use crate::item::adventure::AdventureModePredicate;

// Instead of: BlockItemPacketRewriter1_21_5.updateAdventureModePredicate/1 #77fd4d93
pub(crate) fn update_predicate(of: &AdventureModePredicate) -> Result<AdventureModePredicate, Error> {
    Ok(AdventureModePredicate { predicates: of.predicates.iter().map(|it| it.without_components()).collect(), show_in_tooltip: true })
}
