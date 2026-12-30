use crate::generated::v1_20_3_to_1_20_5::RULES;
use crate::generated::v1_20_3_to_1_20_5::component_rewriter1_20_5 as rewriter;
use crate::item::{Data, Entries, Entry, Item};
use crate::java::{self, NULL, Tags};
use crate::nbt::{Compound, Tag};
use crate::rewriter::{full_name, item, text};
use crate::text::SerializerVersion;
use crate::{Context, Error, ErrorKind};

/// Whether the item of a text is just being converted: those in its own texts nobody sees, so they don't get anything
#[derive(Default)]
struct ConvertingHoverItem(bool);

// Instead of: ComponentRewriter1_20_5.handleShowItem/3 #f9a9634b
pub(crate) fn show_item(context: &mut Context<'_>, tag: &mut Compound, components: Option<&mut Compound>) -> Result<(), Error> {
    text::show_item(RULES, context, tag, components)?;
    let items = RULES.data().items.as_ref().ok_or(NULL)?;
    // A stone if it isn't known, because it can't be air
    let id = items.id(&tag.text("id").ok_or(NULL)?).unwrap_or(1);
    let is_nested = std::mem::replace(&mut context.storage::<ConvertingHoverItem>()?.0, true);
    let own = match tag.remove("tag") {
        Some(Tag::String(_)) if is_nested => None,
        Some(Tag::String(snbt)) => SerializerVersion::V1_20_3.read_snbt(&snbt).ok(),
        Some(_) => return Err(ErrorKind::WrongType { found: "the tag of an item" }.into()),
        None => None,
    };
    let own = own.and_then(|it| if let Tag::Compound(it) = it { Some(it) } else { None });
    let mut new = Item { id, tag: own, ..Item::default() };
    let result = item::to_client(RULES, context, &mut new, false);
    context.storage::<ConvertingHoverItem>()?.0 = is_nested;
    result?;

    match new.id {
        0 => {
            tag.put("id", Tag::String("minecraft:stone".into()));
        }
        id => {
            if let Some(name) = items.mapped_name(id) {
                tag.put("id", Tag::String(full_name(name).into()));
            }
        }
    }
    if new.components.iter().next().is_some()
        && let Ok(components) = to_tag(context, &mut new.components)
    {
        tag.put("components", Tag::Compound(components));
    }
    Ok(())
}

// Instead of: ComponentRewriter1_20_5.toTag/2 #b43ef781
// Needs: ComponentRewriter1_20_5.converters/0
pub(crate) fn to_tag(context: &mut Context<'_>, components: &mut Entries) -> Result<Compound, Error> {
    let mut tag = Compound::new();
    let kinds: Vec<_> = components.iter().map(|it| (it.kind, matches!(it.data, Data::Removed))).collect();
    for (kind, is_removed) in kinds {
        let name = kind.name;
        if is_removed {
            tag.put(format!("!{name}"), Tag::Compound(Compound::new()));
        } else if let Some(value) = rewriter::to_tag(context, kind, components)? {
            tag.put(name, value);
        }
    }
    Ok(tag)
}

/// Both steps ask here, and both know the same ids of components
// Instead of: ComponentRewriter1_20_5.toData/2 #bfea9606
// Instead of: ComponentRewriter1_20_5.readFromTag/3 #01febd51
pub(crate) fn to_data(context: &mut Context<'_>, tag: &Compound) -> Result<Entries, Error> {
    let mut components = Entries::default();
    components.set_lookup(item::lookup(RULES, true));
    let ids = RULES.data().data_components.as_ref().ok_or(NULL)?;
    for (name, value) in tag.iter() {
        let name = name.to_utf8();
        let (name, is_removed) = name.strip_prefix('!').map_or((&*name, false), |it| (it, true));
        let id = ids.mapped_id(name).ok_or(ErrorKind::Malformed("a component"))?;
        let kind = item::types(RULES)?.1.components.get(id)?;
        if is_removed {
            components.put(Entry { kind, id, data: Data::Removed });
        } else {
            rewriter::from_tag(context, kind, &mut components, value)?;
        }
    }
    Ok(components)
}

// Instead of: ComponentRewriter1_20_5.itemToTag/3 #e7a16743
pub(crate) fn item_to_tag(context: &mut Context<'_>, tag: &mut Compound, item: &Item) -> Result<(), Error> {
    let name = RULES.data().items.as_ref().and_then(|it| it.mapped_name(item.id)).ok_or(ErrorKind::Malformed("an item"))?;
    tag.put("id", Tag::String(full_name(name).into()));
    tag.put("count", Tag::Int(item.amount.max(1)));
    let components = to_tag(context, &mut item.components.clone())?;
    if !components.is_empty() {
        tag.put("components", Tag::Compound(components));
    }
    Ok(())
}

// Instead of: ComponentRewriter1_20_5.itemFromTag/2 #adb9c577
pub(crate) fn item_from_tag(context: &mut Context<'_>, tag: &Compound) -> Result<Item, Error> {
    let id = tag.text("id").and_then(|it| RULES.data().items.as_ref()?.mapped_id(&it)).unwrap_or(-1);
    let amount = tag.get("count").and_then(Tag::as_i32).unwrap_or(1);
    if amount < 1 {
        return Err(ErrorKind::Malformed("the amount of an item").into());
    }
    let mut item = Item::new(id, amount);
    if let Some(Tag::Compound(components)) = tag.get("components") {
        item.components = to_data(context, components)?;
    }
    Ok(item)
}

/// Java asks the outer tag for its item, which has none, so there is never more than the first slot. One that gets nothing is a hole, not air.
// Instead of: ComponentRewriter1_20_5.containerFromTag/2 #aefe1e50
pub(crate) fn container_from_tag(context: &mut Context<'_>, tag: &Tag) -> Result<Vec<Item>, Error> {
    let list = java::list_tag(tag)?;
    let mut highest = 0;
    for slot in list.tags().iter().take(256) {
        let slot = java::compound_tag(slot)?;
        if !item_from_tag(context, slot)?.is_empty() {
            highest = slot.get("slot").and_then(Tag::as_i32).unwrap_or(0).max(highest).min(255);
        }
    }
    let mut items = vec![Item::hole(); highest as usize + 1];
    for slot in list.tags() {
        let slot = java::compound_tag(slot)?;
        let Some(Tag::Compound(item)) = slot.get("item") else { return Err(NULL.into()) };
        let item = item_from_tag(context, item)?;
        let place = slot.get("slot").and_then(Tag::as_i32).unwrap_or(0);
        if !item.is_empty()
            && let Some(place) = usize::try_from(place).ok().and_then(|it| items.get_mut(it))
        {
            *place = item;
        }
    }
    Ok(items)
}
