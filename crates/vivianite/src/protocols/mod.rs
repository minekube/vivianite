//! All steps, by the version of the server and the one of the client

pub(crate) mod base;

use crate::generated::STEPS;
use crate::protocol::Protocol;

/// The port of a protocol class, `None` if there is none yet
pub(crate) fn implementation(name: &str) -> Option<&'static dyn Protocol> {
    // Written by tools/transpiler, and as Java does it in tools/java-oracle
    STEPS.iter().find(|it| it.name() == name).copied()
}
