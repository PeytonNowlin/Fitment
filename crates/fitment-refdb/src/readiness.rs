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

    /// Fail before validation if one good link hides a partially imported
    /// mapping. An unassigned position (0) is not a reference to a position.
    pub(crate) fn verify_links(self, conn: &duckdb::Connection) -> Result<()> {
        let checks: &[(&str, &str)] = match self {
            Self::Vcdb => &[
                (
                    "Vehicle.txt",
                    "SELECT 1 FROM vehicle ANTI JOIN base_vehicle USING (base_vehicle_id)",
                ),
                (
                    "VehicleToEngineConfig.txt",
                    "SELECT 1 FROM vehicle_to_engine_config l
                    LEFT JOIN vehicle v USING (vehicle_id)
                    LEFT JOIN engine_config e USING (engine_config_id)
                    WHERE v.vehicle_id IS NULL OR e.engine_config_id IS NULL",
                ),
                (
                    "VehicleToTransmission.txt",
                    "SELECT 1 FROM vehicle_to_transmission ANTI JOIN vehicle USING (vehicle_id)",
                ),
            ],
            Self::Pcdb => &[(
                "CodeMaster.txt",
                "SELECT 1 FROM part_type_position m
                    LEFT JOIN part_type p USING (part_type_id)
                    LEFT JOIN position pos USING (position_id)
                    WHERE (m.part_type_id > 0 AND p.part_type_id IS NULL)
                    OR (m.position_id > 0 AND pos.position_id IS NULL)",
            )],
            Self::Qdb => &[],
        };
        for (name, sql) in checks {
            let mut stmt = conn.prepare(&format!("{sql} LIMIT 1"))?;
            let mut rows = stmt.query([])?;
            ensure!(
                rows.next()?.is_none(),
                "{name} refers to missing records. Replace {} with one complete release or run Basic instead.",
                self.label()
            );
        }
        Ok(())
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
            self.with_conn(|conn| kind.verify_links(conn))?;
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
