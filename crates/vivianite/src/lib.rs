//! Translates packets between versions of Minecraft Java Edition, as ViaVersion, ViaBackwards and ViaRewind do.
//!
//! This is only the translation of one connection: packets go in and come out. Sockets, frames, compression, encryption, the time
//! and random numbers belong to the caller.

mod arc;
mod by_hand;
mod chunk;
mod connection;
#[doc(hidden)]
pub mod data;
mod entity_data;
mod error;
mod generated;
mod input;
#[doc(hidden)]
pub mod inside;
mod item;
mod java;
mod json;
mod key;
mod math;
mod md5;
mod packet;
#[rustfmt::skip]
pub mod packets;
mod particle;
mod path;
mod protocol;
mod protocols;
mod queued;
mod rewriter;
mod route;
mod rsa;
mod shared;
mod sine;
mod squeezed;
mod state;
mod text;
pub mod types;
mod value;
mod version;
mod version_types;
mod wrapper;

pub(crate) use connection::EXTRA_PACKET;
pub use connection::{Clock, Connection, Context, KeyRequest, Options, Output, Random, Verdict};
pub use error::{Error, ErrorKind};
pub use input::Input;
pub use packet::{Direction, PacketSet, PacketType, State};
pub use path::{Step, find_path};
pub use protocol::{MappedTo, Protocol};
pub use route::{Route, Settings};
pub use value::Value;
pub use version::ProtocolVersion;
pub use vivianite_nbt as nbt;
pub use wrapper::Wrapper;
