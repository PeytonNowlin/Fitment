use crate::{schema, RefDb};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dataset {
    Vcdb,
    Pcdb,
    Qdb,
}

impl Dataset {
    pub const ALL: [Self; 3] = [Self::Vcdb, Self::Pcdb, Self::Qdb];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vcdb => "Vehicles (VCdb)",
            Self::Pcdb => "Parts (PCdb)",
            Self::Qdb => "Qualifiers (Qdb)",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Vcdb => "vcdb",
            Self::Pcdb => "pcdb",
            Self::Qdb => "qdb",
        }
    }

    pub fn files(self) -> &'static [&'static str] {
        match self {
            Self::Vcdb => &[
                "BaseVehicle.txt",
                "Vehicle.txt",
                "EngineConfig.txt",
                "VehicleToEngineConfig.txt",
            ],
            Self::Pcdb => &["Parts.txt", "Positions.txt", "CodeMaster.txt"],
            Self::Qdb => &["Qualifier.txt"],
        }
    }

    pub fn release(self, meta: &std::collections::BTreeMap<String, String>) -> Option<String> {
        if let Some(value) = meta.get(&format!("{}_release", self.key())) {
            return crate::normalize_date(value);
        }
        // Pre-wizard imports may only have the original folder name. Ignore parent paths.
        let path = meta.get(&format!("{}_imported", self.key()))?;
        crate::setup::date_in_name(path.rsplit(['/', '\\']).next()?)
    }

    fn row_table(self) -> &'static str {
        match self {
            Self::Vcdb => "base_vehicle",
            Self::Pcdb => "part_type",
            Self::Qdb => "qualifier",
        }
    }

    // A nonempty table alone isn't sufficient. Mapping rows have to resolve.
    pub(crate) fn usable(self) -> &'static str {
        match self {
            Self::Vcdb => "SELECT 1 FROM base_vehicle b JOIN vehicle v USING(base_vehicle_id)
                JOIN vehicle_to_engine_config l USING(vehicle_id) JOIN engine_config e USING(engine_config_id)
                WHERE b.base_vehicle_id > 0 AND v.vehicle_id > 0 AND e.engine_config_id > 0 AND e.engine_base_id > 0 LIMIT 1",
            Self::Pcdb => "SELECT 1 FROM part_type p JOIN part_type_position m USING(part_type_id)
                JOIN position pos USING(position_id) WHERE p.part_type_id > 0 AND pos.position_id > 0 LIMIT 1",
            Self::Qdb => "SELECT 1 FROM qualifier WHERE qualifier_id > 0 LIMIT 1",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetInfo {
    pub kind: Dataset,
    pub rows: u64,
    pub release: Option<String>,
}

impl RefDb {
    pub fn require_complete(&self) -> Result<Vec<DatasetInfo>> {
        let meta = self
            .meta()
            .context("Unrecognized reference set. Set up Enhanced or run Basic instead.")?;
        ensure!(
            meta.get("schema_version").map(String::as_str) == Some(schema::SCHEMA_VERSION),
            "Incompatible reference set. Set up Enhanced or run Basic instead."
        );
        let mut result = Vec::new();
        let mut missing = Vec::new();
        for kind in Dataset::ALL {
            let present = meta.contains_key(&format!("{}_imported", kind.key()))
                && self
                    .with_conn(|conn| {
                        let mut stmt = conn.prepare(kind.usable())?;
                        let mut rows = stmt.query([])?;
                        Ok(rows.next()?.is_some())
                    })
                    .with_context(|| {
                        format!(
                            "Cannot read {}. Replace the set or run Basic instead.",
                            kind.label()
                        )
                    })?;
            if !present {
                missing.push(kind.label());
                continue;
            }
            result.push(DatasetInfo {
                kind,
                release: kind.release(&meta),
                rows: self.count_table(kind.row_table())?,
            });
        }
        ensure!(
            missing.is_empty(),
            "Enhanced needs {}. Finish setup or run Basic instead.",
            missing.join(", ")
        );
        Ok(result)
    }
}
