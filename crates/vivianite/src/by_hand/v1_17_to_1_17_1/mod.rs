//! Books that are only texts since 1.17.1, and levels of enchantments that the client doesn't show any more

use crate::generated::v1_17_to_1_17_1::RULES;
use crate::item::Item;
use crate::java::{self, NULL, Tags, tag_to_int, tag_to_short};
use crate::key::Key;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::rewriter::item::backup_name;
use crate::types::{BOOLEAN, Named, Text, VAR_INT};
use crate::version_types::OPTIONAL_ITEM1_13_2;
use crate::{Context, Error, Wrapper};

static PAGE: Named<Text> = Named::new("page", Text::with_max(8192));
static TITLE: Named<Text> = Named::new("title", Text::with_max(128));
const MAX_PAGES: usize = 200;
const WRITABLE_BOOK: i32 = 942;

// Instead of: Protocol1_17To1_17_1.registerPackets/0 EDIT_BOOK #ffb7792d
pub(crate) fn edit_book(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let slot = wrapper.read(VAR_INT)?;
    let mut pages = Vec::new();
    for _ in 0..wrapper.read(VAR_INT)? {
        let page = wrapper.read(&PAGE)?;
        if pages.len() < MAX_PAGES {
            pages.push(Tag::String(page.into()));
        }
    }
    // Old servers don't like a book without pages
    if pages.is_empty() {
        pages.push(Tag::String("".into()));
    }
    let mut tag = Compound::new();
    tag.put("pages", Tag::List(List::from_tags(pages)));
    let is_signed = wrapper.read(BOOLEAN)?;
    if is_signed {
        tag.put("title", Tag::String(wrapper.read(&TITLE)?.into()));
        tag.put("author", Tag::String(context.connection.username.as_deref().ok_or(NULL)?.into()));
    }
    wrapper.write(&OPTIONAL_ITEM1_13_2, Some(Item { id: WRITABLE_BOOK, amount: 1, tag: Some(tag), ..Item::default() }));
    wrapper.write(BOOLEAN, is_signed);
    wrapper.write(VAR_INT, slot);
    Ok(())
}

/// Shows the enchantments as lines if a client since 1.17.1 would show another level for one of them
// Instead of: ItemPacketRewriter1_17_1.replaceInvalidEnchantments/2 #d13dfef4
pub(crate) fn replace_invalid_enchantments(tag: &mut Compound, key: &str) -> Result<(), Error> {
    let Some(enchantments) = tag.list_of(key, TagKind::Compound) else { return Ok(()) };
    let level = |it: &Compound| it.number_tag("lvl").map_or(0, tag_to_short);
    let enchantments = || enchantments.tags().iter().filter_map(Tag::as_compound);
    if enchantments().all(|it| (0..=255).contains(&level(it))) {
        return Ok(());
    }
    let mut lines = Vec::new();
    for enchantment in enchantments() {
        let Some(id) = enchantment.text("id") else { continue };
        let Key { namespace, path } = Key::parse(&id)?;
        let level = level(enchantment);
        lines.push(Tag::String(
            format!(
                "{{\"italic\":false,\"color\":\"gray\",\"translate\":\"enchantment.{namespace}.{path}\",\"extra\":[\" \",{{\"translate\":\"enchantment.level.{level}\"}}]}}"
            )
            .into(),
        ));
    }

    // Both lists have one backup of what is shown, which is made from the tag as it was
    let is_backed_up = ["Enchantments", "StoredEnchantments"].iter().any(|it| tag.contains(&backup_name(RULES, it)));
    tag.put(backup_name(RULES, key), Tag::Byte(1));
    let hidden = tag.number_tag("HideFlags").cloned();
    if let Some(hidden) = hidden.clone().filter(|_| !is_backed_up) {
        tag.put(backup_name(RULES, "HideFlags"), hidden);
    }
    let bit = if key == "Enchantments" { 1 } else { 1 << 5 };
    tag.put("HideFlags", Tag::Byte((hidden.as_ref().map_or(0, tag_to_int) | bit) as i8));
    match tag.compound("display").cloned() {
        Some(display) if !is_backed_up => {
            tag.put(backup_name(RULES, "display"), Tag::Compound(display));
        }
        Some(_) => {}
        None => {
            tag.put("display", Tag::Compound(Compound::new()));
        }
    }
    let display = tag.compound_mut("display").ok_or(NULL)?;
    if display.list_of("Lore", TagKind::String).is_none() {
        display.put("Lore", Tag::List(List::of(TagKind::String)));
    }
    let lore = display.list_of_mut("Lore", TagKind::String).ok_or(NULL)?;
    if !lines.is_empty() {
        // Java can't write a list whose kind it doesn't know once there is something in it
        java::check(lore.kind().is_some())?;
        lines.extend(std::mem::replace(lore, List::of(TagKind::String)).into_tags());
        *lore = List::from_tags(lines);
    }
    Ok(())
}
