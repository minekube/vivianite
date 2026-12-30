use crate::{Error, ErrorKind};
use std::ops::{Deref, DerefMut};
use vivianite_nbt::Reader;

/// The bytes of a packet that are not read yet
#[derive(Debug, Clone)]
pub struct Input<'a> {
    reader: Reader<'a>,
    depth: u32,
    max_depth: u32,
    /// Whether this is what we have kept ourselves of an object that Java has copied
    pub(crate) is_copy: bool,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/NestingLimiter.java
impl<'a> Input<'a> {
    /// What a client may nest
    pub(crate) const SERVERBOUND_DEPTH: u32 = 128;
    /// Java has no limit for what a server sends and trusts its stack
    pub(crate) const CLIENTBOUND_DEPTH: u32 = 512;

    pub fn new(data: &'a [u8], max_depth: u32) -> Self {
        Self { reader: Reader::new(data), depth: 0, max_depth, is_copy: false }
    }

    /// `Type.readTrackingDepth`, for types that can contain themselves
    pub fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        if self.depth >= self.max_depth {
            return Err(ErrorKind::Limit("the depth of a value").into());
        }
        self.depth += 1;
        let result = read(self);
        self.depth -= 1;
        result
    }

    /// Reads from the next bytes only. What is left of them is skipped.
    pub fn part<T>(&mut self, length: usize, read: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        let reader = Reader::new(self.reader.take(length)?);
        read(&mut Self { reader, ..*self })
    }
}

impl<'a> Deref for Input<'a> {
    type Target = Reader<'a>;

    fn deref(&self) -> &Self::Target {
        &self.reader
    }
}

impl DerefMut for Input<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.reader
    }
}
