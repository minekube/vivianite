//! NBT as ViaNBT reads and writes it.
//!
//! Compounds keep the order of insertion, lists of several types are unwrapped and wrapped as Java does, and what a hostile
//! peer sends has a limit in size, depth and number of tags.

mod limiter;
mod reader;
mod tag;
mod text;

pub use limiter::Limiter;
pub use reader::Reader;
pub use tag::{Compound, List, Tag, TagKind};
pub use text::Text;

/// Why something could not be read or written
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The input ended in the middle of a value
    End,
    /// Larger, deeper or with more tags than allowed
    Limit,
    /// No tag has this id
    UnknownTag(i8),
    /// A negative length
    NegativeLength,
    /// Text that is no modified UTF-8
    MalformedText,
    /// Text that needs more than 65,535 bytes
    TextTooLong,
    /// A list with tags whose kind it was never told
    UndecidedList,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::End => f.write_str("the input ended too early"),
            Error::Limit => f.write_str("NBT is larger than allowed"),
            Error::UnknownTag(id) => write!(f, "no NBT tag has the id {id}"),
            Error::NegativeLength => f.write_str("a length in NBT is negative"),
            Error::MalformedText => f.write_str("text in NBT is malformed"),
            Error::TextTooLong => f.write_str("text is too long for NBT"),
            Error::UndecidedList => f.write_str("a list with tags doesn't know their kind"),
        }
    }
}

impl std::error::Error for Error {}
