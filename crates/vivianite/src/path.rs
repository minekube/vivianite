//! Which steps lie between two versions

use crate::ProtocolVersion;
use crate::protocol::Protocol;
use crate::protocols::implementation;
use std::collections::{HashSet, VecDeque};

/// One protocol class of ViaVersion, ViaBackwards or ViaRewind
#[derive(Clone, Copy)]
pub struct Step {
    /// Its name in Java
    pub name: &'static str,
    pub clients: &'static [ProtocolVersion],
    pub server: ProtocolVersion,
}

impl Step {
    pub fn protocol(&self) -> Option<&'static dyn Protocol> {
        implementation(self.name)
    }

    /// `AbstractProtocol.getClientVersion`
    pub fn client(&self) -> ProtocolVersion {
        self.clients.iter().copied().max().unwrap_or(self.server)
    }
}

impl std::fmt::Debug for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

macro_rules! steps {
    ($($name:ident: $($client:ident)|+ => $server:ident,)*) => {
        /// In the order in which Java registers them
        pub(crate) static STEPS: &[Step] = &[$(Step {
            name: stringify!($name),
            clients: &[$(ProtocolVersion::$client),+],
            server: ProtocolVersion::$server,
        }),*];
    };
}

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/ViaBackwardsPlatform.java
// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/ViaRewindPlatform.java
steps! {
    Protocol1_8To1_9: V1_9 => V1_8,
    Protocol1_9To1_9_1: V1_9_1 | V1_9_2 => V1_9,
    Protocol1_9_1To1_9_3: V1_9_3 => V1_9_2,
    Protocol1_9_3To1_10: V1_10 => V1_9_3,
    Protocol1_10To1_11: V1_11 => V1_10,
    Protocol1_11To1_11_1: V1_11_1 => V1_11,
    Protocol1_11_1To1_12: V1_12 => V1_11_1,
    Protocol1_12To1_12_1: V1_12_1 => V1_12,
    Protocol1_12_1To1_12_2: V1_12_2 => V1_12_1,
    Protocol1_12_2To1_13: V1_13 => V1_12_2,
    Protocol1_13To1_13_1: V1_13_1 => V1_13,
    Protocol1_13_1To1_13_2: V1_13_2 => V1_13_1,
    Protocol1_13_2To1_14: V1_14 => V1_13_2,
    Protocol1_14To1_14_1: V1_14_1 => V1_14,
    Protocol1_14_1To1_14_2: V1_14_2 => V1_14_1,
    Protocol1_14_2To1_14_3: V1_14_3 => V1_14_2,
    Protocol1_14_3To1_14_4: V1_14_4 => V1_14_3,
    Protocol1_14_4To1_15: V1_15 => V1_14_4,
    Protocol1_15To1_15_1: V1_15_1 => V1_15,
    Protocol1_15_1To1_15_2: V1_15_2 => V1_15_1,
    Protocol1_15_2To1_16: V1_16 => V1_15_2,
    Protocol1_16To1_16_1: V1_16_1 => V1_16,
    Protocol1_16_1To1_16_2: V1_16_2 => V1_16_1,
    Protocol1_16_2To1_16_3: V1_16_3 => V1_16_2,
    Protocol1_16_3To1_16_4: V1_16_4 => V1_16_3,
    Protocol1_16_4To1_17: V1_17 => V1_16_4,
    Protocol1_17To1_17_1: V1_17_1 => V1_17,
    Protocol1_17_1To1_18: V1_18 => V1_17_1,
    Protocol1_18To1_18_2: V1_18_2 => V1_18,
    Protocol1_18_2To1_19: V1_19 => V1_18_2,
    Protocol1_19To1_19_1: V1_19_1 => V1_19,
    Protocol1_19_1To1_19_3: V1_19_3 => V1_19_1,
    Protocol1_19_3To1_19_4: V1_19_4 => V1_19_3,
    Protocol1_19_4To1_20: V1_20 => V1_19_4,
    Protocol1_20To1_20_2: V1_20_2 => V1_20,
    Protocol1_20_2To1_20_3: V1_20_3 => V1_20_2,
    Protocol1_20_3To1_20_5: V1_20_5 => V1_20_3,
    Protocol1_20_5To1_21: V1_21 => V1_20_5,
    Protocol1_21To1_21_2: V1_21_2 => V1_21,
    Protocol1_21_2To1_21_4: V1_21_4 => V1_21_2,
    Protocol1_21_4To1_21_5: V1_21_5 => V1_21_4,
    Protocol1_21_5To1_21_6: V1_21_6 => V1_21_5,
    Protocol1_21_6To1_21_7: V1_21_7 => V1_21_6,
    Protocol1_21_7To1_21_9: V1_21_9 => V1_21_7,
    Protocol1_21_9To1_21_11: V1_21_11 => V1_21_9,
    Protocol1_21_11To26_1: V26_1 => V1_21_11,
    Protocol26_1To26_2: V26_2 => V26_1,
    Protocol26_2To26_3: V26_3 => V26_2,
    Protocol26_3To26_4: V26_4 => V26_3,
    Protocol26_4To26_4_1: V26_4_1 => V26_4,
    Protocol1_9_1To1_9: V1_9 => V1_9_1,
    Protocol1_9_3To1_9_1: V1_9_1 | V1_9_2 => V1_9_3,
    Protocol1_10To1_9_3: V1_9_3 => V1_10,
    Protocol1_11To1_10: V1_10 => V1_11,
    Protocol1_11_1To1_11: V1_11 => V1_11_1,
    Protocol1_12To1_11_1: V1_11_1 => V1_12,
    Protocol1_12_1To1_12: V1_12 => V1_12_1,
    Protocol1_12_2To1_12_1: V1_12_1 => V1_12_2,
    Protocol1_13To1_12_2: V1_12_2 => V1_13,
    Protocol1_13_1To1_13: V1_13 => V1_13_1,
    Protocol1_13_2To1_13_1: V1_13_1 => V1_13_2,
    Protocol1_14To1_13_2: V1_13_2 => V1_14,
    Protocol1_14_1To1_14: V1_14 => V1_14_1,
    Protocol1_14_2To1_14_1: V1_14_1 => V1_14_2,
    Protocol1_14_3To1_14_2: V1_14_2 => V1_14_3,
    Protocol1_14_4To1_14_3: V1_14_3 => V1_14_4,
    Protocol1_15To1_14_4: V1_14_4 => V1_15,
    Protocol1_15_1To1_15: V1_15 => V1_15_1,
    Protocol1_15_2To1_15_1: V1_15_1 => V1_15_2,
    Protocol1_16To1_15_2: V1_15_2 => V1_16,
    Protocol1_16_1To1_16: V1_16 => V1_16_1,
    Protocol1_16_2To1_16_1: V1_16_1 => V1_16_2,
    Protocol1_16_3To1_16_2: V1_16_2 => V1_16_3,
    Protocol1_16_4To1_16_3: V1_16_3 => V1_16_4,
    Protocol1_17To1_16_4: V1_16_4 => V1_17,
    Protocol1_17_1To1_17: V1_17 => V1_17_1,
    Protocol1_18To1_17_1: V1_17_1 => V1_18,
    Protocol1_18_2To1_18: V1_18 => V1_18_2,
    Protocol1_19To1_18_2: V1_18_2 => V1_19,
    Protocol1_19_1To1_19: V1_19 => V1_19_1,
    Protocol1_19_3To1_19_1: V1_19_1 => V1_19_3,
    Protocol1_19_4To1_19_3: V1_19_3 => V1_19_4,
    Protocol1_20To1_19_4: V1_19_4 => V1_20,
    Protocol1_20_2To1_20: V1_20 => V1_20_2,
    Protocol1_20_3To1_20_2: V1_20_2 => V1_20_3,
    Protocol1_20_5To1_20_3: V1_20_3 => V1_20_5,
    Protocol1_21To1_20_5: V1_20_5 => V1_21,
    Protocol1_21_2To1_21: V1_21 => V1_21_2,
    Protocol1_21_4To1_21_2: V1_21_2 => V1_21_4,
    Protocol1_21_5To1_21_4: V1_21_4 => V1_21_5,
    Protocol1_21_6To1_21_5: V1_21_5 => V1_21_6,
    Protocol1_21_7To1_21_6: V1_21_6 => V1_21_7,
    Protocol1_21_9To1_21_7: V1_21_7 => V1_21_9,
    Protocol1_21_11To1_21_9: V1_21_9 => V1_21_11,
    Protocol26_1To1_21_11: V1_21_11 => V26_1,
    Protocol26_2To26_1: V26_1 => V26_2,
    Protocol26_3To26_2: V26_2 => V26_3,
    Protocol26_4To26_3: V26_3 => V26_4,
    Protocol26_4_1To26_4: V26_4 => V26_4_1,
    Protocol1_7_6_10To1_7_2_5: V1_7_2 => V1_7_6,
    Protocol1_8To1_7_6_10: V1_7_6 => V1_8,
    Protocol1_9To1_8: V1_8 => V1_9,
}

/// More steps than this are never tried
const MAX_STEPS: usize = 50;

/// The steps from the client's version to the server's, the one next to the client first. `None` if there is no way, and nothing in it
/// if the versions are the same.
///
/// It goes from the client on and never away from the server's version, unless a single step leads there.
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/ProtocolManagerImpl.java
pub fn find_path(client: ProtocolVersion, server: ProtocolVersion) -> Option<Vec<Step>> {
    if client == server {
        return Some(Vec::new());
    }
    let distance = |it: ProtocolVersion| server.number().abs_diff(it.number());
    let mut visited = HashSet::from([client]);
    let mut queue = VecDeque::from([(client, Vec::new())]);
    while let Some((version, path)) = queue.pop_front() {
        if path.len() > MAX_STEPS {
            continue;
        }
        let next = || STEPS.iter().filter(|it| it.clients.contains(&version));
        let with = |step: &Step| path.iter().copied().chain([*step]).collect::<Vec<_>>();
        if let Some(direct) = next().find(|it| it.server == server) {
            return Some(with(direct));
        }
        for step in next() {
            if distance(step.server) <= distance(version) && visited.insert(step.server) {
                queue.push_back((step.server, with(step)));
            }
        }
    }
    None
}
