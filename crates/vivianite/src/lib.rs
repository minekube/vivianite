//! Translates packets between versions of Minecraft Java Edition, as ViaVersion, ViaBackwards and ViaRewind do.
//!
//! This is only the translation of one connection: packets go in and come out. Sockets, frames, compression, encryption, the time
//! and random numbers belong to the caller.

mod connection;
#[doc(hidden)]
pub mod data;
mod error;
mod input;
#[doc(hidden)]
pub mod inside;
#[expect(dead_code, reason = "the packets with items come next")]
mod item;
mod key;
mod packet;
#[rustfmt::skip]
pub mod packets;
mod path;
mod protocol;
mod protocols;
mod rewriter;
mod route;
mod shared;
mod state;
pub mod types;
mod value;
mod version;
mod wrapper;

pub use connection::{Connection, Context, Options, Output, Random, Verdict};
pub use error::{Error, ErrorKind};
pub use input::Input;
pub use packet::{Direction, PacketSet, PacketType, State};
pub use path::{Step, find_path};
pub use protocol::{MappedTo, Protocol};
pub use route::Route;
pub use value::Value;
pub use version::ProtocolVersion;
pub use vivianite_nbt as nbt;
pub use wrapper::Wrapper;
