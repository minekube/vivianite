//! What a step has to know of single blocks after it has sent them

use std::collections::BTreeMap;

use crate::types::BlockPosition;
use crate::{Error, ErrorKind};

/// So many a server can have in what one client sees. Java has no limit.
const MAX_BLOCKS: usize = 1 << 18;

/// The numbers of a chunk first, so that all blocks of one stand together
type Key = (i32, i32, i32, i32, i32);

/// A map of positions of blocks, of which all of a chunk can go at once
#[derive(Debug, Clone)]
pub(crate) struct Blocks<V>(BTreeMap<Key, V>);

impl<V> Default for Blocks<V> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

fn key(it: BlockPosition) -> Key {
    (it.x >> 4, it.z >> 4, it.y, it.z, it.x)
}

impl<V> Blocks<V> {
    pub(crate) fn put(&mut self, position: BlockPosition, value: V) -> Result<(), Error> {
        self.0.insert(key(position), value);
        if self.0.len() > MAX_BLOCKS { Err(ErrorKind::Limit("the number of kept blocks").into()) } else { Ok(()) }
    }

    pub(crate) fn get(&self, position: BlockPosition) -> Option<&V> {
        self.0.get(&key(position))
    }

    pub(crate) fn get_mut(&mut self, position: BlockPosition) -> Option<&mut V> {
        self.0.get_mut(&key(position))
    }

    pub(crate) fn remove(&mut self, position: BlockPosition) -> Option<V> {
        self.0.remove(&key(position))
    }

    pub(crate) fn remove_chunk(&mut self, x: i32, z: i32) {
        let first = (x, z, i32::MIN, i32::MIN, i32::MIN);
        while let Some((key, _)) = self.0.range(first..).next().filter(|(it, _)| (it.0, it.1) == (x, z)) {
            let key = *key;
            self.0.remove(&key);
        }
    }

    /// Of 16 blocks in height
    pub(crate) fn remove_section(&mut self, x: i32, y: i32, z: i32) {
        let first = y << 4;
        self.0.extract_if((x, z, first, i32::MIN, i32::MIN)..(x, z, first + 16, i32::MIN, i32::MIN), |_, _| true).for_each(drop);
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_goes_alone() {
        let at = |x, z| BlockPosition { x, y: 7, z };
        let mut blocks = Blocks::default();
        for (value, it) in [at(-1, 0), at(0, 0), at(15, 15), at(16, 0), at(0, 16)].into_iter().enumerate() {
            assert!(blocks.put(it, value).is_ok());
        }
        blocks.remove_chunk(0, 0);
        assert_eq!(
            [at(-1, 0), at(0, 0), at(15, 15), at(16, 0), at(0, 16)].map(|it| blocks.get(it).copied()),
            [Some(0), None, None, Some(3), Some(4)]
        );
    }

    #[test]
    fn there_are_not_too_many() {
        let mut blocks = Blocks::default();
        let all = (0..=MAX_BLOCKS as i32).map(|x| blocks.put(BlockPosition { x, y: 0, z: 0 }, ()));
        assert_eq!(all.filter(Result::is_err).count(), 1);
    }
}
