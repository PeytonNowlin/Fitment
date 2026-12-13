//! Optional VCdb relationships. Each row describes one configuration on a
//! particular vehicle. Keep the values together so that two valid options on
//! different configurations cannot combine into a fictitious match.
use crate::import::ascii::{optional_table_file, READ_CSV_OPTS};
use anyhow::{ensure, Context, Result};
use duckdb::Connection;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const TRANSMISSION_LINK: &str = "VehicleToTransmission.txt";

struct Source {
    group: &'static str,
    link: &'static str,
    key: &'static str,
    table: Option<&'static str>,
    // Order defines the three stored values for a configuration. The input
    // column and the ACES field name are deliberately defined in one place.
    fields: &'static [(&'static str, &'static str)],
}

const SOURCES: &[Source] = &[
    Source {
        group: "drive",
        link: "VehicleToDriveType.txt",
        key: "DriveTypeID",
        table: None,
        fields: &[("DriveTypeID", "drive_type_id")],
    },
    Source {
        group: "wheelbase",
        link: "VehicleToWheelBase.txt",
        key: "WheelBaseID",
        table: None,
        fields: &[("WheelBaseID", "wheel_base_id")],
    },
    Source {
        group: "body_code",
        link: "VehicleToMfrBodyCode.txt",
        key: "MfrBodyCodeID",
        table: None,
        fields: &[("MfrBodyCodeID", "mfr_body_code_id")],
    },
    Source {
        group: "body",
        link: "VehicleToBodyStyleConfig.txt",
        key: "BodyStyleConfigID",
        table: Some("BodyStyleConfig.txt"),
        fields: &[
            ("BodyTypeID", "body_type_id"),
            ("BodyNumDoorsID", "body_num_doors_id"),
        ],
    },
    Source {
        group: "bed",
        link: "VehicleToBedConfig.txt",
        key: "BedConfigID",
        table: Some("BedConfig.txt"),
        fields: &[
            ("BedTypeID", "bed_type_id"),
            ("BedLengthID", "bed_length_id"),
        ],
    },
    Source {
        group: "brakes",
        link: "VehicleToBrakeConfig.txt",
        key: "BrakeConfigID",
        table: Some("BrakeConfig.txt"),
        fields: &[
            ("FrontBrakeTypeID", "front_brake_type_id"),
            ("RearBrakeTypeID", "rear_brake_type_id"),
            ("BrakeSystemID", "brake_system_id"),
        ],
    },
    Source {
        group: "steering",
        link: "VehicleToSteeringConfig.txt",
        key: "SteeringConfigID",
        table: Some("SteeringConfig.txt"),
        fields: &[
            ("SteeringSystemID", "steering_system_id"),
            ("SteeringTypeID", "steering_type_id"),
        ],
    },
    Source {
        group: "gearbox",
        link: "Transmission.txt",
        key: "TransmissionBaseID",
        table: Some("TransmissionBase.txt"),
        fields: &[
            ("TransmissionControlTypeID", "transmission_control_type_id"),
            ("TransmissionNumSpeedsID", "transmission_num_speeds_id"),
            ("TransmissionID", "transmission_id"),
        ],
    },
];

pub(crate) fn files() -> impl Iterator<Item = &'static str> {
    std::iter::once(TRANSMISSION_LINK).chain(
        SOURCES
            .iter()
            .flat_map(|s| std::iter::once(s.link).chain(s.table)),
    )
}

pub(crate) fn columns(table: &str) -> Vec<&'static str> {
    for source in SOURCES {
        if table == source.link {
            return vec![
                if table == "Transmission.txt" {
                    "TransmissionID"
                } else {
                    "VehicleID"
                },
                source.key,
            ];
        }
        if source.table == Some(table) {
            return std::iter::once(source.key)
                .chain(
                    source
                        .fields
                        .iter()
                        .map(|f| f.0)
                        .filter(|&col| col != "TransmissionID"),
                )
                .collect();
        }
    }
    Vec::new()
}

pub(crate) fn verify_pairs(names: &BTreeSet<&str>) -> Result<()> {
    for source in SOURCES {
        if let Some(table) = source.table {
            ensure!(
                names.contains(table) == names.contains(source.link),
                "Vehicles (VCdb) needs {} and {} together. Choose the complete download.",
                source.link,
                table
            );
        }
    }
    ensure!(
        !names.contains("Transmission.txt") || names.contains(TRANSMISSION_LINK),
        "Vehicles (VCdb) is missing {TRANSMISSION_LINK}."
    );
    Ok(())
}

pub(crate) fn import(conn: &Connection, dir: &Path) -> Result<()> {
    let mut paths = BTreeMap::new();
    for name in files() {
        if let Some(path) = optional_table_file(dir, name)? {
            paths.insert(name, path);
        }
    }
    verify_pairs(&paths.keys().copied().collect())?;
    conn.execute("DELETE FROM vehicle_equipment", [])?;
    for source in SOURCES {
        let Some(link) = paths.get(source.link) else {
            continue;
        };
        let mut paths_to_read = vec![link.to_string_lossy().into_owned()];
        // Only fixed identifiers from SOURCES enter SQL. User paths are parameters.
        let mut from = format!("read_csv(?, {READ_CSV_OPTS}) l");
        let mut vehicle = "l.VehicleID";
        let mut unresolved = format!("l.{} IS NULL", source.key);
        if let Some(table) = source.table {
            paths_to_read.push(paths[table].to_string_lossy().into_owned());
            let key = source.key;
            if source.link == "Transmission.txt" {
                // Start from the assigned transmissions. Unassigned rows in
                // the dictionary should not affect catalog lookup coverage.
                from = format!(
                    "vehicle_to_transmission t LEFT JOIN {from}
                     ON t.transmission_id=CAST(l.TransmissionID AS INTEGER)"
                );
                vehicle = "t.vehicle_id";
            }
            from.push_str(&format!(
                " LEFT JOIN read_csv(?, {READ_CSV_OPTS}) c
                  ON CAST(l.{key} AS INTEGER)=CAST(c.{key} AS INTEGER)"
            ));
            unresolved = format!("c.{key} IS NULL");
        }
        let mut projection = ["NULL".to_string(), "NULL".to_string(), "NULL".to_string()];
        for (index, (col, _)) in source.fields.iter().enumerate() {
            let alias = if source.table.is_none() || *col == "TransmissionID" {
                "l"
            } else {
                "c"
            };
            projection[index] = format!("CAST({alias}.{col} AS INTEGER)");
        }
        let sql = format!(
            "INSERT INTO vehicle_equipment
             SELECT DISTINCT CASE WHEN {unresolved} OR v.vehicle_id IS NULL
                THEN error('Unresolved vehicle mapping') ELSE v.vehicle_id END,
                '{}', {} FROM {from}
             LEFT JOIN vehicle v ON v.vehicle_id=CAST({vehicle} AS INTEGER)",
            source.group,
            projection.join(", ")
        );
        let n = conn
            .execute(&sql, duckdb::params_from_iter(paths_to_read.iter()))
            .with_context(|| {
                format!(
                    "Cannot load {}. Check the vehicle and {} links in this release.",
                    source.link, source.key
                )
            })?;
        ensure!(n > 0, "No usable vehicle mappings in {}.", source.link);
    }
    Ok(())
}

pub(crate) fn table_exists(conn: &Connection) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT count(*) FROM information_schema.tables
         WHERE table_schema='main' AND table_name='vehicle_equipment'",
        [],
        |row| row.get(0),
    )?;
    Ok(count != 0)
}

type Values = [u32; 3];
type Entry = (u32, Values);

pub(crate) struct Equipment {
    rows: [Vec<Entry>; SOURCES.len()],
}

impl Equipment {
    pub(crate) fn load(conn: &Connection) -> Result<Self> {
        let mut result = Self {
            rows: Default::default(),
        };
        // Earlier schema-2 files are still usable for the original checks.
        if !table_exists(conn)? {
            return Ok(result);
        }
        for (idx, source) in SOURCES.iter().enumerate() {
            let mut stmt = conn.prepare(
                "SELECT vehicle_id, value_a, value_b, value_c
                 FROM vehicle_equipment WHERE family=? ORDER BY vehicle_id",
            )?;
            let mut rows = stmt.query([source.group])?;
            while let Some(row) = rows.next()? {
                let values = [
                    row.get::<_, Option<u32>>(1)?.unwrap_or(0),
                    row.get::<_, Option<u32>>(2)?.unwrap_or(0),
                    row.get::<_, Option<u32>>(3)?.unwrap_or(0),
                ];
                if values != [0; 3] {
                    result.rows[idx].push((row.get(0)?, values));
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn require(&self, field: &str) -> Result<()> {
        for (i, source) in SOURCES.iter().enumerate() {
            if let Some(slot) = source.fields.iter().position(|(_, name)| *name == field) {
                // Called once per requested field. A populated companion column
                // is not evidence that the requested field was supplied.
                ensure!(
                    self.rows[i].iter().any(|(_, values)| values[slot] != 0),
                    "Enhanced needs {}{} with {} values. Update Vehicles (VCdb) or run Basic instead.",
                    source.link,
                    source
                        .table
                        .map(|name| format!(" and {name}"))
                        .unwrap_or_default(),
                    source.fields[slot].0
                );
            }
        }
        Ok(())
    }

    pub(crate) fn matches(&self, vehicle: u32, wanted: &Requested) -> bool {
        wanted.groups().all(|(i, expected)| {
            let rows = &self.rows[i];
            let start = rows.partition_point(|(id, _)| *id < vehicle);
            rows[start..]
                .iter()
                .take_while(|(id, _)| *id == vehicle)
                .any(|(_, actual)| expected.iter().zip(actual).all(|(a, b)| *a == 0 || a == b))
        })
    }
}

#[derive(Default)]
pub(crate) struct Requested {
    values: [Values; SOURCES.len()],
    mask: u16,
}

impl Requested {
    pub(crate) fn from_attributes(attrs: &BTreeMap<&str, Option<u32>>) -> Self {
        let mut result = Self::default();
        for (i, source) in SOURCES.iter().enumerate() {
            for (slot, (_, name)) in source.fields.iter().enumerate() {
                if let Some(Some(id)) = attrs.get(name) {
                    result.values[i][slot] = *id;
                    // A simple transmission ID uses the original link table.
                    if *name != "transmission_id" {
                        result.mask |= 1 << i;
                    }
                }
            }
        }
        result
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.mask == 0
    }

    fn groups(&self) -> impl Iterator<Item = (usize, &Values)> {
        self.values
            .iter()
            .enumerate()
            .filter(|(i, _)| self.mask & (1 << i) != 0)
    }

    pub(crate) fn append_conditions(&self, sql: &mut String, params: &mut Vec<u32>) {
        for (i, values) in self.groups() {
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM vehicle_equipment e
                 WHERE e.vehicle_id=v.vehicle_id AND e.family='{}'",
                SOURCES[i].group
            ));
            for (column, value) in ["value_a", "value_b", "value_c"].iter().zip(values) {
                if *value != 0 {
                    sql.push_str(&format!(" AND e.{column}=?"));
                    params.push(*value);
                }
            }
            sql.push(')');
        }
    }
}
