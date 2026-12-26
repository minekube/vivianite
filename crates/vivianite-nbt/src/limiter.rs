use crate::Error;

/// Counts what is read. The numbers are what the values would need in Java, not their bytes on the wire.
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/limiter/TagLimiter.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/limiter/TagLimiterImpl.java
#[derive(Debug, Clone)]
pub struct Limiter {
    max_bytes: i64,
    bytes: i64,
    tags: u32,
}

impl Limiter {
    pub const DEFAULT_MAX_BYTES: i32 = 2_097_152;
    pub const MAX_LEVELS: u32 = 512;
    pub const MAX_TAGS: u32 = 262_144;

    pub fn new(max_bytes: i32) -> Self {
        Self { max_bytes: i64::from(max_bytes), bytes: 0, tags: 0 }
    }

    pub(crate) fn count_bytes(&mut self, bytes: i64) -> Result<(), Error> {
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes >= self.max_bytes { Err(Error::Limit) } else { Ok(()) }
    }

    pub(crate) fn count_tag(&mut self) -> Result<(), Error> {
        self.tags = self.tags.saturating_add(1);
        if self.tags >= Self::MAX_TAGS { Err(Error::Limit) } else { Ok(()) }
    }

    pub(crate) fn check_level(&self, level: u32) -> Result<(), Error> {
        if level >= Self::MAX_LEVELS { Err(Error::Limit) } else { Ok(()) }
    }
}

impl Default for Limiter {
    fn default() -> Self {
        Self::new(Self::DEFAULT_MAX_BYTES)
    }
}
