//! Items of which the client only sends hashes

use super::hash::UNKNOWN;
use crate::data::IdMap;
use crate::types::{Named, Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};
use std::collections::HashMap;

/// An item with the hashes of its components by their ids
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/HashedStructuredItem.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/item/OriginalHashedItem.java
#[derive(Debug, Clone, Default)]
pub(crate) struct HashedItem {
    pub(crate) id: i32,
    pub(crate) amount: i32,
    hashes: Vec<(i32, i32)>,
    removed: Vec<i32>,
    /// The step in whose version this item is, so that the steps before it leave it as it is
    pub(crate) original_of: Option<&'static str>,
}

impl HashedItem {
    pub(crate) fn new(id: i32, amount: i32) -> Self {
        Self { id, amount, ..Self::default() }
    }

    pub(crate) fn original_of(self, step: &'static str) -> Self {
        Self { original_of: Some(step), ..self }
    }

    pub(crate) fn hashes(&self) -> &[(i32, i32)] {
        &self.hashes
    }

    pub(crate) fn removed(&self) -> &[i32] {
        &self.removed
    }

    pub(crate) fn has_components(&self) -> bool {
        !self.hashes.is_empty() || !self.removed.is_empty()
    }

    pub(crate) fn hash(&self, id: i32) -> Option<i32> {
        self.hashes.iter().find(|it| it.0 == id).map(|it| it.1)
    }

    pub(crate) fn put(&mut self, id: i32, hash: i32) {
        match self.hashes.iter_mut().find(|it| it.0 == id) {
            Some(entry) => entry.1 = hash,
            None => self.hashes.push((id, hash)),
        }
    }

    pub(crate) fn put_removed(&mut self, id: i32) {
        if !self.removed.contains(&id) {
            self.removed.push(id);
        }
    }

    pub(crate) fn remove_hash(&mut self, id: i32) {
        self.hashes.retain(|it| it.0 != id);
    }

    /// `updateHashedItemDataComponentIds`: one id after the other, so a new id can take the place of one that has yet to change
    pub(crate) fn update_ids(&mut self, ids: &IdMap) {
        for id in self.hashes.iter().map(|it| it.0).collect::<Vec<_>>() {
            let new = ids.get(id);
            if new == Some(id) {
                continue;
            }
            let hash = self.hash(id).unwrap_or(0);
            self.remove_hash(id);
            if let Some(new) = new {
                self.put(new, hash);
            }
        }
        for id in self.removed.clone() {
            let new = ids.get(id);
            if new == Some(id) {
                continue;
            }
            self.removed.retain(|it| *it != id);
            if let Some(new) = new {
                self.put_removed(new);
            }
        }
    }

    /// Whether both have the same components, in any order
    pub(crate) fn has_same_components(&self, other: &Self) -> bool {
        self.hashes.len() == other.hashes.len()
            && self.removed.len() == other.removed.len()
            && self.hashes.iter().all(|(id, hash)| other.hash(*id) == Some(*hash))
            && self.removed.iter().all(|it| other.removed.contains(it))
    }
}

boxed!(HashedItem);

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/HashedItemType1_21_5.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct HashedItemType;

static HASHED_ITEM_TYPE: Named<HashedItemType> = Named::new("HASHED_ITEM", HashedItemType);
pub(crate) const HASHED_ITEM: &Named<HashedItemType> = &HASHED_ITEM_TYPE;

impl HashedItemType {
    const MAX_COMPONENTS: usize = 256;

    fn length(input: &mut Input<'_>) -> Result<usize, Error> {
        let length = VarInt::get_length(input)?;
        if length > Self::MAX_COMPONENTS { Err(ErrorKind::Limit("the components of an item").into()) } else { Ok(length) }
    }

    fn component(input: &mut Input<'_>) -> Result<i32, Error> {
        let id = VarInt::get(input)?;
        if (0..=255).contains(&id) { Ok(id) } else { Err(ErrorKind::Malformed("the id of a component").into()) }
    }
}

impl Type for HashedItemType {
    type Value = HashedItem;

    fn read(&self, input: &mut Input<'_>) -> Result<HashedItem, Error> {
        if input.i8()? == 0 {
            return Ok(HashedItem::default());
        }
        let mut item = HashedItem::new(VarInt::get(input)?, VarInt::get(input)?);
        for _ in 0..Self::length(input)? {
            item.put(Self::component(input)?, input.i32()?);
        }
        for _ in 0..Self::length(input)? {
            item.put_removed(Self::component(input)?);
        }
        Ok(item)
    }

    fn write(&self, output: &mut Vec<u8>, item: &HashedItem) -> Result<(), Error> {
        let is_there = item.id != 0 && item.amount > 0;
        output.push(is_there.into());
        if is_there {
            VarInt::put(output, item.id);
            VarInt::put(output, item.amount);
            VarInt::put_length(output, item.hashes.len())?;
            for (id, hash) in &item.hashes {
                VarInt::put(output, *id);
                output.extend_from_slice(&hash.to_be_bytes());
            }
            VarInt::put_length(output, item.removed.len())?;
            item.removed.iter().for_each(|it| VarInt::put(output, *it));
        }
        Ok(())
    }
}

/// The items that the client has, as the server knows them, by the hash of their custom data
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/item/ItemHasherBase.java
#[derive(Default)]
pub(crate) struct OriginalItems {
    items: HashMap<i32, (u64, HashedItem)>,
    /// Counts every use, to forget what was not used for the longest time
    uses: u64,
}

impl OriginalItems {
    const MAX: usize = 1024;

    pub(crate) fn put(&mut self, custom_data: i32, item: HashedItem) {
        if self.items.len() >= Self::MAX && !self.items.contains_key(&custom_data) {
            let oldest = self.items.iter().min_by_key(|it| it.1.0).map(|it| *it.0);
            oldest.map(|it| self.items.remove(&it));
        }
        self.uses += 1;
        self.items.insert(custom_data, (self.uses, item));
    }

    /// The item that the server knows, with the amount and the hashes of the client where ours aren't known
    pub(crate) fn get(&mut self, custom_data: i32, of_client: &HashedItem) -> Option<HashedItem> {
        self.uses += 1;
        let (last_use, item) = self.items.get_mut(&custom_data)?;
        *last_use = self.uses;
        let mut item = item.clone();
        for (id, hash) in &mut item.hashes {
            if *hash as u32 == UNKNOWN {
                *hash = of_client.hash(*id).unwrap_or(*hash);
            }
        }
        item.amount = of_client.amount;
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_item_is_forgotten() {
        let mut items = OriginalItems::default();
        let limit = OriginalItems::MAX as i32;
        (0..limit).for_each(|it| items.put(it, HashedItem::new(it, 1)));
        let of_client = HashedItem::new(0, 5);
        assert_eq!(items.get(0, &of_client).map(|it| (it.id, it.amount)), Some((0, 5)));
        items.put(limit, HashedItem::new(limit, 1));
        assert!(items.get(0, &of_client).is_some() && items.get(1, &of_client).is_none());
        assert_eq!(items.items.len(), OriginalItems::MAX);
    }
}
