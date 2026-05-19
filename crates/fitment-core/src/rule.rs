use crate::severity::Severity;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;

/// Stable rule identifier (e.g. `FIT001`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RuleId(pub String);

impl RuleId {
    pub const FIT001: &'static str = "FIT001";
    pub const FIT002: &'static str = "FIT002";
    pub const FIT003: &'static str = "FIT003";
    pub const FIT004: &'static str = "FIT004";
    pub const FIT005: &'static str = "FIT005";
    pub const FIT006: &'static str = "FIT006";
    pub const FIT007: &'static str = "FIT007";
    pub const FIT008: &'static str = "FIT008";

    pub fn xsd_structure() -> Self {
        Self(Self::FIT001.into())
    }
    pub fn duplicate_app() -> Self {
        Self(Self::FIT002.into())
    }
    pub fn overlap() -> Self {
        Self(Self::FIT003.into())
    }
    pub fn cnc_overlap() -> Self {
        Self(Self::FIT004.into())
    }
    pub fn vcdb_basevehicle() -> Self {
        Self(Self::FIT005.into())
    }
    pub fn vcdb_attributes() -> Self {
        Self(Self::FIT006.into())
    }
    pub fn pcdb_parttype_position() -> Self {
        Self(Self::FIT007.into())
    }
    pub fn qdb_qualifier() -> Self {
        Self(Self::FIT008.into())
    }

    pub fn help_uri(&self) -> String {
        format!(
            "https://github.com/fitment-validator/fitment/blob/main/docs/cli.md#{}",
            self.0.to_lowercase()
        )
    }

    pub fn default_severity(&self) -> Severity {
        match self.0.as_str() {
            Self::FIT001 | Self::FIT005 | Self::FIT006 | Self::FIT007 | Self::FIT008 => {
                Severity::Error
            }
            Self::FIT002 | Self::FIT003 | Self::FIT004 => Severity::Warning,
            _ => Severity::Warning,
        }
    }

    pub fn name(&self) -> &'static str {
        match self.0.as_str() {
            Self::FIT001 => "xsd-structure",
            Self::FIT002 => "duplicate-app",
            Self::FIT003 => "overlap",
            Self::FIT004 => "cnc-overlap",
            Self::FIT005 => "vcdb-basevehicle",
            Self::FIT006 => "vcdb-attributes",
            Self::FIT007 => "pcdb-parttype-position",
            Self::FIT008 => "qdb-qualifier",
            _ => "unknown",
        }
    }
}

impl<T: Borrow<str>> From<T> for RuleId {
    fn from(s: T) -> Self {
        Self(s.borrow().to_string())
    }
}

impl std::fmt::Display for RuleId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
