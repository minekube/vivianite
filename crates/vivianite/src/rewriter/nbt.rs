//! Finds tags whose names may have the namespace of Minecraft or not
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/util/TagUtil.java

use crate::key::Key;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::{Error, ErrorKind};

/// Where Java fails because something isn't there
pub(crate) const MISSING: ErrorKind = ErrorKind::Malformed("a tag that lacks something");

const PREFIXES: [&str; 2] = ["minecraft:", ""];

fn is_named(name: &Text, prefix: &str, key: &str) -> bool {
    name.as_bytes().strip_prefix(prefix.as_bytes()) == Some(key.as_bytes())
}

/// The tag with the full name if `is` holds for it, otherwise the one without the namespace
fn find_if<'a>(tag: &'a mut Compound, key: &str, is: impl Fn(&Tag) -> bool) -> Option<&'a mut Tag> {
    let prefix = PREFIXES.into_iter().find(|it| tag.iter().any(|(name, tag)| is_named(name, it, key) && is(tag)))?;
    tag.iter_mut().find(|(name, _)| is_named(name, prefix, key)).map(|it| it.1)
}

/// `getNamespacedTag`
pub(crate) fn find<'a>(tag: &'a mut Compound, key: &str) -> Option<&'a mut Tag> {
    find_if(tag, key, |_| true)
}

/// `getNamespacedCompoundTag`
pub(crate) fn find_compound<'a>(tag: &'a mut Compound, key: &str) -> Option<&'a mut Compound> {
    find_if(tag, key, |it| matches!(it, Tag::Compound(_)))?.as_compound_mut()
}

/// `getNamespacedTagList`
pub(crate) fn find_list<'a>(tag: &'a mut Compound, key: &str) -> Option<&'a mut List> {
    find_if(tag, key, |it| matches!(it, Tag::List(_)))?.as_list_mut()
}

/// `getNamespacedCompoundTagList`
pub(crate) fn find_compounds<'a>(tag: &'a mut Compound, key: &str) -> Option<&'a mut List> {
    find_if(tag, key, |it| it.as_list().is_some_and(|it| is_list_of(it, TagKind::Compound)))?.as_list_mut()
}

/// `getRegistryEntries`: the entries of a registry in the packet of a login
pub(crate) fn entries<'a>(tag: &'a mut Compound, key: &str) -> Option<&'a mut List> {
    list_of(find_compound(tag, key)?, "value", TagKind::Compound)
}

/// `containsNamespaced`
pub(crate) fn contains(tag: &Compound, key: &str) -> bool {
    tag.iter().any(|(name, _)| PREFIXES.iter().any(|it| is_named(name, it, key)))
}

/// `removeNamespaced`: only the first one that is there
pub(crate) fn remove(tag: &mut Compound, key: &str) -> bool {
    tag.remove(&format!("minecraft:{key}")).or_else(|| tag.remove(key)).is_some()
}

fn is_list_of(list: &List, kind: TagKind) -> bool {
    list.kind() == Some(kind) || list.kind().is_none() && !list.is_mixed()
}

/// `getListTag(String, Class)`
pub(crate) fn list_of<'a>(tag: &'a mut Compound, name: &str, kind: TagKind) -> Option<&'a mut List> {
    tag.get_mut(name)?.as_list_mut().filter(|it| is_list_of(it, kind))
}

/// `getListTag(String, CompoundTag.class)` and then each of them
pub(crate) fn compounds<'a>(tag: &'a mut Compound, name: &str) -> Option<impl Iterator<Item = &'a mut Compound>> {
    Some(list_of(tag, name, TagKind::Compound)?.iter_mut().filter_map(Tag::as_compound_mut))
}

/// `getCompoundTag`
pub(crate) fn compound<'a>(tag: &'a mut Compound, name: &str) -> Option<&'a mut Compound> {
    tag.get_mut(name)?.as_compound_mut()
}

/// `getString`
pub(crate) fn text(tag: &Compound, name: &str) -> Option<String> {
    tag.get(name)?.as_text().map(|it| it.to_utf8().into_owned())
}

/// `Key.equals`, which fails for an invalid name
pub(crate) fn is_key(identifier: Option<&str>, key: &str) -> Result<bool, Error> {
    let Some(identifier) = identifier else { return Ok(false) };
    let identifier = Key::parse(identifier)?;
    Ok(identifier == Key::parse(key)?)
}
