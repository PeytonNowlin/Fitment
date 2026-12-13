//! What the engine actually checked. Shared by all presentation formats.
use crate::rule::RuleId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Basic,
    Enhanced,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Enhanced => "Enhanced",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    pub mode: Mode,
    pub input_version: Option<String>,
    pub rules_version: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<ReferenceDate>,
    pub checked: Vec<String>,
    pub skipped: Vec<String>,
    pub stopped_early: bool,
    pub suppressed: usize,
    pub filtered: usize,
}

impl Coverage {
    pub fn new(mode: Mode, input_version: Option<String>, stopped_early: bool) -> Self {
        let rules = [
            RuleId::FIT001,
            RuleId::FIT002,
            RuleId::FIT003,
            RuleId::FIT004,
            RuleId::FIT005,
            RuleId::FIT006,
            RuleId::FIT007,
            RuleId::FIT008,
        ]
        .map(str::to_owned);
        let n = match (stopped_early, mode) {
            (true, _) => 1,
            (_, Mode::Basic) => 4,
            (_, Mode::Enhanced) => 8,
        };
        Self {
            mode,
            input_version,
            rules_version: crate::schema::CANONICAL_ACES_VERSION.into(),
            references: Vec::new(),
            checked: rules[..n].to_vec(),
            skipped: rules[n..].to_vec(),
            stopped_early,
            suppressed: 0,
            filtered: 0,
        }
    }

    pub fn description(&self) -> &'static str {
        if self.stopped_early {
            "Stopped after structure checks. Catalog and reference checks were skipped."
        } else if self.mode == Mode::Basic {
            "Structure, duplicates and overlaps checked. Vehicle, part and qualifier IDs were not checked."
        } else {
            "Structure, duplicates, overlaps and supported vehicle, part and qualifier IDs checked."
        }
    }
}

/// This record intentionally omits import paths and reference records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceDate {
    pub label: String,
    pub catalog: Option<String>,
    pub release: Option<String>,
    pub status: String,
}

pub fn reference_dates(
    header: &crate::Header,
    data: &[fitment_refdb::DatasetInfo],
) -> Vec<ReferenceDate> {
    use fitment_refdb::{normalize_date, Dataset};
    data.iter()
        .map(|dataset| {
            let catalog = match dataset.kind {
                Dataset::Vcdb => &header.vcdb_version_date,
                Dataset::Pcdb => &header.pcdb_version_date,
                Dataset::Qdb => &header.qdb_version_date,
            }
            .as_deref()
            .and_then(normalize_date);
            let release = dataset.release.as_deref().and_then(normalize_date);
            let status = match (&catalog, &release) {
                (Some(a), Some(b)) if a == b => "match",
                (Some(_), Some(_)) => "mismatch",
                _ => "unknown",
            };
            ReferenceDate {
                label: dataset.kind.label().into(),
                catalog,
                release,
                status: status.into(),
            }
        })
        .collect()
}
