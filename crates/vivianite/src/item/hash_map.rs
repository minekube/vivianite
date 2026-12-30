//! The order in which a `HashMap` of Java with texts as its keys gives back what was put into it.
//!
//! Java writes some components in this order, and it doesn't depend on chance: `String.hashCode` is part of its specification.

/// The table grows when it is fuller than that
const LOAD: (usize, usize) = (3, 4);
/// A chain that becomes this long makes a small table grow too
const LONG_CHAIN: usize = 8;
const SMALL_TABLE: usize = 64;

/// A text of Java
pub(crate) trait Key: Clone + Eq + std::hash::Hash {
    fn units(&self) -> impl Iterator<Item = u16>;
}

impl Key for String {
    fn units(&self) -> impl Iterator<Item = u16> {
        self.encode_utf16()
    }
}

impl Key for &str {
    fn units(&self) -> impl Iterator<Item = u16> {
        self.encode_utf16()
    }
}

impl Key for crate::nbt::Text {
    fn units(&self) -> impl Iterator<Item = u16> {
        self.units()
    }
}

fn hash(key: &impl Key) -> u32 {
    let hash = key.units().fold(0_u32, |hash, unit| hash.wrapping_mul(31).wrapping_add(unit.into()));
    hash ^ (hash >> 16)
}

/// Removes duplicates and sorts the rest as a map would that they are put into one after another.
///
/// Chains that are longer than eight in a table of 64 or more become trees in Java, whose order this doesn't know. That needs
/// eight names that somebody has chosen for it.
pub(crate) fn in_order<K: Key, V>(entries: Vec<(K, V)>) -> Vec<(K, V)> {
    sorted(entries, 16)
}

/// The same for a `new HashMap<>(map)`, whose table is as small as it can be. The entries have to be in the order of the first map.
pub(crate) fn in_order_of_copy<K: Key, V>(entries: Vec<(K, V)>) -> Vec<(K, V)> {
    // Since Java 19. Before it, three quarters of a power of two entries got a table twice as large.
    let buckets = (entries.len() * LOAD.1).div_ceil(LOAD.0).next_power_of_two();
    sorted(entries, buckets)
}

fn sorted<K: Key, V>(entries: Vec<(K, V)>, mut buckets: usize) -> Vec<(K, V)> {
    let mut kept = Vec::<(u32, K, V)>::with_capacity(entries.len());
    let mut places = std::collections::HashMap::<K, usize>::with_capacity(entries.len());
    let mut chains = vec![0_usize; buckets];
    let bucket = |hash: u32, buckets: usize| hash as usize & (buckets - 1);
    for (key, value) in entries {
        if let Some(entry) = places.get(&key).and_then(|&it| kept.get_mut(it)) {
            entry.2 = value;
            continue;
        }
        let hash = hash(&key);
        places.insert(key.clone(), kept.len());
        kept.push((hash, key, value));
        let chain = chains.get_mut(bucket(hash, buckets)).map_or(0, |it| {
            *it += 1;
            *it
        });
        let mut grow = usize::from(chain > LONG_CHAIN && buckets < SMALL_TABLE);
        // Both reasons can come together
        if kept.len() > (buckets << grow) * LOAD.0 / LOAD.1 {
            grow += 1;
        }
        if grow > 0 {
            buckets <<= grow;
            chains = vec![0; buckets];
            for (hash, ..) in &kept {
                if let Some(chain) = chains.get_mut(bucket(*hash, buckets)) {
                    *chain += 1;
                }
            }
        }
    }
    kept.sort_by_key(|it| bucket(it.0, buckets));
    kept.into_iter().map(|(_, key, value)| (key, value)).collect()
}
