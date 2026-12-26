//! All steps, by the version of the server and the one of the client

pub(crate) mod base;
mod v26_3_to_26_4;
mod v26_4_1_to_26_4;
mod v26_4_to_26_3;
mod v26_4_to_26_4_1;

use crate::protocol::Protocol;

/// The port of a protocol class, `None` if there is none yet
pub(crate) fn implementation(name: &str) -> Option<&'static dyn Protocol> {
    static PORTED: &[&dyn Protocol] = &[
        &v26_3_to_26_4::Protocol26_3To26_4,
        &v26_4_to_26_4_1::Protocol26_4To26_4_1,
        &v26_4_1_to_26_4::Protocol26_4_1To26_4,
        &v26_4_to_26_3::Protocol26_4To26_3,
    ];
    PORTED.iter().find(|it| it.name() == name).copied()
}
