//! All steps, by the version of the server and the one of the client

pub(crate) mod base;
mod v1_14_to_1_13_2;
mod v1_19_4_to_1_19_3;
mod v1_19_to_1_18_2;
mod v1_21_2_to_1_21;
mod v1_21_9_to_1_21_7;
mod v1_9_to_1_8;
mod v26_3_to_26_2;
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

/// A step whose port has begun. Only [crate::Route::outline] takes it.
pub(crate) fn in_progress(name: &str) -> Option<&'static dyn Protocol> {
    static BEGUN: &[&dyn Protocol] = &[
        &v26_3_to_26_2::Protocol26_3To26_2,
        &v1_21_9_to_1_21_7::Protocol1_21_9To1_21_7,
        &v1_21_2_to_1_21::Protocol1_21_2To1_21,
        &v1_19_4_to_1_19_3::Protocol1_19_4To1_19_3,
        &v1_19_to_1_18_2::Protocol1_19To1_18_2,
        &v1_14_to_1_13_2::Protocol1_14To1_13_2,
        &v1_9_to_1_8::Protocol1_9To1_8,
    ];
    BEGUN.iter().find(|it| it.name() == name).copied()
}
