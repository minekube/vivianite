//! The versions of the protocol

/// A version of the protocol. Several versions of the game can have the same one.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/version/ProtocolVersion.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtocolVersion(i32);

macro_rules! versions {
    ($($name:ident = $number:literal, $text:literal;)*) => {
        impl ProtocolVersion {
            $(pub const $name: Self = Self($number);)*

            /// All that Vivianite knows, the oldest is first
            pub const ALL: &[Self] = &[$(Self::$name),*];

            /// The versions of the game that have it, `None` if it is unknown
            pub fn name(self) -> Option<&'static str> {
                match self {
                    $(Self::$name => Some($text),)*
                    _ => None,
                }
            }
        }
    };
}

versions! {
    V1_7_2 = 4, "1.7.2-1.7.5";
    V1_7_6 = 5, "1.7.6-1.7.10";
    V1_8 = 47, "1.8.x";
    V1_9 = 107, "1.9";
    V1_9_1 = 108, "1.9.1";
    V1_9_2 = 109, "1.9.2";
    V1_9_3 = 110, "1.9.3-1.9.4";
    V1_10 = 210, "1.10.x";
    V1_11 = 315, "1.11";
    V1_11_1 = 316, "1.11.1-1.11.2";
    V1_12 = 335, "1.12";
    V1_12_1 = 338, "1.12.1";
    V1_12_2 = 340, "1.12.2";
    V1_13 = 393, "1.13";
    V1_13_1 = 401, "1.13.1";
    V1_13_2 = 404, "1.13.2";
    V1_14 = 477, "1.14";
    V1_14_1 = 480, "1.14.1";
    V1_14_2 = 485, "1.14.2";
    V1_14_3 = 490, "1.14.3";
    V1_14_4 = 498, "1.14.4";
    V1_15 = 573, "1.15";
    V1_15_1 = 575, "1.15.1";
    V1_15_2 = 578, "1.15.2";
    V1_16 = 735, "1.16";
    V1_16_1 = 736, "1.16.1";
    V1_16_2 = 751, "1.16.2";
    V1_16_3 = 753, "1.16.3";
    V1_16_4 = 754, "1.16.4-1.16.5";
    V1_17 = 755, "1.17";
    V1_17_1 = 756, "1.17.1";
    V1_18 = 757, "1.18-1.18.1";
    V1_18_2 = 758, "1.18.2";
    V1_19 = 759, "1.19";
    V1_19_1 = 760, "1.19.1-1.19.2";
    V1_19_3 = 761, "1.19.3";
    V1_19_4 = 762, "1.19.4";
    V1_20 = 763, "1.20-1.20.1";
    V1_20_2 = 764, "1.20.2";
    V1_20_3 = 765, "1.20.3-1.20.4";
    V1_20_5 = 766, "1.20.5-1.20.6";
    V1_21 = 767, "1.21-1.21.1";
    V1_21_2 = 768, "1.21.2-1.21.3";
    V1_21_4 = 769, "1.21.4";
    V1_21_5 = 770, "1.21.5";
    V1_21_6 = 771, "1.21.6";
    V1_21_7 = 772, "1.21.7-1.21.8";
    V1_21_9 = 773, "1.21.9-1.21.10";
    V1_21_11 = 774, "1.21.11";
    V26_1 = 775, "26.1-26.1.2";
    V26_2 = 776, "26.2";
    V26_3 = 777, "26.3";
    V26_4 = 778, "26.4";
    V26_4_1 = 779, "26.4.1";
}

impl ProtocolVersion {
    pub const fn from_number(number: i32) -> Self {
        Self(number)
    }

    pub const fn number(self) -> i32 {
        self.0
    }

    pub fn is_known(self) -> bool {
        self.name().is_some()
    }

    /// Each version of the game that has it, the oldest is first: 1.18 and 1.18.1
    pub fn names(self) -> impl Iterator<Item = String> {
        let name = self.name().unwrap_or_default();
        let (first, last) = name.split_once('-').unwrap_or((name, name));
        let (first, last) = first.strip_suffix(".x").map_or((first, last), |it| (it, name));
        let patch = |name: &str| name.splitn(3, '.').nth(2).map_or(0, |it| if it == "x" { 9 } else { it.parse().unwrap_or(0) });
        let minor = first.splitn(3, '.').take(2).collect::<Vec<_>>().join(".");
        (patch(first)..=patch(last))
            .filter(move |_| self.is_known())
            .map(move |it: u8| if it == 0 { minor.clone() } else { format!("{minor}.{it}") })
    }

    /// The version with this name, as `names` gives it, or as `name` does
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().rev().copied().find(|it| it.name() == Some(name) || it.names().any(|it| it == name))
    }
}

impl std::fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.name() {
            Some(name) => f.write_str(name),
            None => write!(f, "unknown ({})", self.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ProtocolVersion as Version;

    #[test]
    fn names() {
        let names = |it: Version| it.names().collect::<Vec<_>>();
        assert_eq!(names(Version::V1_18), ["1.18", "1.18.1"]);
        assert_eq!(names(Version::V1_7_2), ["1.7.2", "1.7.3", "1.7.4", "1.7.5"]);
        assert_eq!(names(Version::V26_4_1), ["26.4.1"]);
        assert_eq!(names(Version::V1_8).last().map(String::as_str), Some("1.8.9"));
        assert!(names(Version::from_number(1)).is_empty());
        for (name, version) in [
            ("1.8", Version::V1_8),
            ("1.8.9", Version::V1_8),
            ("1.8.x", Version::V1_8),
            ("26.1.1", Version::V26_1),
            ("1.21", Version::V1_21),
        ] {
            assert_eq!(Version::from_name(name), Some(version), "{name}");
        }
        assert!(Version::ALL.iter().all(|it| it.names().all(|name| Version::from_name(&name) == Some(*it))));
        assert_eq!(["", "1.7", "1.99", "auto"].map(Version::from_name), [None; 4]);
    }
}
