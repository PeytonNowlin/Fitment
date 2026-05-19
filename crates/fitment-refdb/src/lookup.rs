use anyhow::Result;
use duckdb::Connection;
use std::collections::{BTreeMap, HashMap, HashSet};

/// In-memory sets loaded once for O(1) refdb validation over large ACES files.
pub struct RefDbLookup {
    pub base_vehicles: HashSet<u32>,
    pub part_types: HashSet<u32>,
    pub part_type_positions: HashSet<(u32, u32)>,
    pub positions: HashSet<u32>,
    pub qualifiers: HashSet<u32>,
    vehicle_rows: HashMap<u32, Vec<VehicleRow>>,
    engine_combos_by_bv: HashMap<u32, Vec<EngineCombo>>,
    transmission_rows: HashMap<(u32, u32), Vec<VehicleRow>>,
    has_engine_data: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct VehicleRow {
    sub_model_id: Option<u32>,
    region_id: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EngineCombo {
    sub_model_id: Option<u32>,
    region_id: Option<u32>,
    engine_base_id: Option<u32>,
    engine_designation_id: Option<u32>,
    engine_vin_id: Option<u32>,
    valves_id: Option<u32>,
    fuel_type_id: Option<u32>,
    aspiration_id: Option<u32>,
    cylinder_head_type_id: Option<u32>,
    engine_version_id: Option<u32>,
}

pub fn load_lookup(conn: &Connection) -> Result<RefDbLookup> {
    eprintln!("fitment: loading reference data into memory…");

    let base_vehicles = load_u32_column(conn, "SELECT base_vehicle_id FROM base_vehicle")?;
    eprintln!("  base vehicles: {}", base_vehicles.len());

    let part_types = load_u32_column(conn, "SELECT part_type_id FROM part_type")?;
    eprintln!("  part types: {}", part_types.len());

    let part_type_positions = load_u32_pairs(
        conn,
        "SELECT part_type_id, position_id FROM part_type_position",
    )?;
    eprintln!("  part type/position pairs: {}", part_type_positions.len());

    let positions = load_u32_column(conn, "SELECT position_id FROM position")?;
    eprintln!("  positions: {}", positions.len());

    let qualifiers = load_u32_column(conn, "SELECT qualifier_id FROM qualifier")?;
    eprintln!("  qualifiers: {}", qualifiers.len());

    let vehicle_rows = load_vehicle_rows(conn)?;
    let vehicle_combo_count: usize = vehicle_rows.values().map(Vec::len).sum();
    eprintln!("  vehicle submodel/region combos: {vehicle_combo_count}");

    let has_engine_data = table_has_rows(conn, "engine_config")?;
    let engine_combos_by_bv = if has_engine_data {
        load_engine_combos(conn)?
    } else {
        HashMap::new()
    };
    let engine_combo_count: usize = engine_combos_by_bv.values().map(Vec::len).sum();
    eprintln!("  engine combos: {engine_combo_count}");

    let transmission_rows = if table_has_rows(conn, "vehicle_to_transmission")? {
        load_transmission_rows(conn)?
    } else {
        HashMap::new()
    };
    let transmission_combo_count: usize = transmission_rows.values().map(Vec::len).sum();
    eprintln!("  transmission combos: {transmission_combo_count}");

    Ok(RefDbLookup {
        base_vehicles,
        part_types,
        part_type_positions,
        positions,
        qualifiers,
        vehicle_rows,
        engine_combos_by_bv,
        transmission_rows,
        has_engine_data,
    })
}

impl RefDbLookup {
    pub fn basevehicle_exists(&self, id: u32) -> bool {
        self.base_vehicles.contains(&id)
    }

    pub fn part_type_exists(&self, id: u32) -> bool {
        self.part_types.contains(&id)
    }

    pub fn position_valid_for_part_type(&self, part_type_id: u32, position_id: u32) -> bool {
        if self
            .part_type_positions
            .contains(&(part_type_id, position_id))
        {
            return true;
        }
        self.positions.contains(&position_id)
    }

    pub fn qualifier_exists(&self, id: u32) -> bool {
        self.qualifiers.contains(&id)
    }

    pub fn valid_vehicle_combo(
        &self,
        base_vehicle_id: u32,
        attrs: &BTreeMap<&str, Option<u32>>,
    ) -> bool {
        if !self.basevehicle_exists(base_vehicle_id) {
            return false;
        }

        let engine_attrs = [
            "engine_base_id",
            "engine_designation_id",
            "engine_vin_id",
            "valves_id",
            "fuel_type_id",
            "aspiration_id",
            "cylinder_head_type_id",
            "engine_version_id",
        ];
        let has_engine = engine_attrs
            .iter()
            .any(|k| attrs.get(*k).and_then(|v| *v).is_some());
        let transmission_id = attrs.get("transmission_id").and_then(|v| *v);

        if has_engine {
            if !self.has_engine_data {
                return false;
            }
            let Some(combos) = self.engine_combos_by_bv.get(&base_vehicle_id) else {
                return false;
            };
            return combos
                .iter()
                .any(|combo| engine_combo_matches(combo, attrs));
        }

        if let Some(tid) = transmission_id {
            if self.transmission_rows.is_empty() {
                return false;
            }
            let Some(rows) = self.transmission_rows.get(&(base_vehicle_id, tid)) else {
                return false;
            };
            return rows.iter().any(|row| vehicle_row_matches(row, attrs));
        }

        let sub_model_id = attrs.get("sub_model_id").and_then(|v| *v);
        let region_id = attrs.get("region_id").and_then(|v| *v);
        if sub_model_id.is_none() && region_id.is_none() {
            return true;
        }
        let Some(rows) = self.vehicle_rows.get(&base_vehicle_id) else {
            return false;
        };
        rows.iter().any(|row| vehicle_row_matches(row, attrs))
    }
}

/// App attribute present → must equal VCdb row; omitted → wildcard (matches query.rs).
fn optional_attr_matches(app: Option<u32>, db: Option<u32>) -> bool {
    match app {
        None => true,
        Some(a) => db == Some(a),
    }
}

fn vehicle_row_matches(row: &VehicleRow, attrs: &BTreeMap<&str, Option<u32>>) -> bool {
    optional_attr_matches(attrs.get("sub_model_id").and_then(|v| *v), row.sub_model_id)
        && optional_attr_matches(attrs.get("region_id").and_then(|v| *v), row.region_id)
}

fn engine_combo_matches(combo: &EngineCombo, attrs: &BTreeMap<&str, Option<u32>>) -> bool {
    optional_attr_matches(
        attrs.get("sub_model_id").and_then(|v| *v),
        combo.sub_model_id,
    ) && optional_attr_matches(attrs.get("region_id").and_then(|v| *v), combo.region_id)
        && optional_attr_matches(
            attrs.get("engine_base_id").and_then(|v| *v),
            combo.engine_base_id,
        )
        && optional_attr_matches(
            attrs.get("engine_designation_id").and_then(|v| *v),
            combo.engine_designation_id,
        )
        && optional_attr_matches(
            attrs.get("engine_vin_id").and_then(|v| *v),
            combo.engine_vin_id,
        )
        && optional_attr_matches(attrs.get("valves_id").and_then(|v| *v), combo.valves_id)
        && optional_attr_matches(
            attrs.get("fuel_type_id").and_then(|v| *v),
            combo.fuel_type_id,
        )
        && optional_attr_matches(
            attrs.get("aspiration_id").and_then(|v| *v),
            combo.aspiration_id,
        )
        && optional_attr_matches(
            attrs.get("cylinder_head_type_id").and_then(|v| *v),
            combo.cylinder_head_type_id,
        )
        && optional_attr_matches(
            attrs.get("engine_version_id").and_then(|v| *v),
            combo.engine_version_id,
        )
}

fn load_vehicle_rows(conn: &Connection) -> Result<HashMap<u32, Vec<VehicleRow>>> {
    let mut stmt =
        conn.prepare("SELECT DISTINCT base_vehicle_id, sub_model_id, region_id FROM vehicle")?;
    let mut rows = stmt.query([])?;
    let mut map: HashMap<u32, Vec<VehicleRow>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let bv: u32 = row.get(0)?;
        let entry = VehicleRow {
            sub_model_id: row.get(1)?,
            region_id: row.get(2)?,
        };
        map.entry(bv).or_default().push(entry);
    }
    Ok(map)
}

fn load_engine_combos(conn: &Connection) -> Result<HashMap<u32, Vec<EngineCombo>>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT DISTINCT
            v.base_vehicle_id,
            v.sub_model_id,
            v.region_id,
            ec.engine_base_id,
            ec.engine_designation_id,
            ec.engine_vin_id,
            ec.valves_id,
            ec.fuel_type_id,
            ec.aspiration_id,
            ec.cylinder_head_type_id,
            ec.engine_version_id
        FROM vehicle v
        INNER JOIN vehicle_to_engine_config vtec ON v.vehicle_id = vtec.vehicle_id
        INNER JOIN engine_config ec ON ec.engine_config_id = vtec.engine_config_id
        "#,
    )?;
    let mut rows = stmt.query([])?;
    let mut map: HashMap<u32, Vec<EngineCombo>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let bv: u32 = row.get(0)?;
        let combo = EngineCombo {
            sub_model_id: row.get(1)?,
            region_id: row.get(2)?,
            engine_base_id: row.get(3)?,
            engine_designation_id: row.get(4)?,
            engine_vin_id: row.get(5)?,
            valves_id: row.get(6)?,
            fuel_type_id: row.get(7)?,
            aspiration_id: row.get(8)?,
            cylinder_head_type_id: row.get(9)?,
            engine_version_id: row.get(10)?,
        };
        map.entry(bv).or_default().push(combo);
    }
    Ok(map)
}

fn load_transmission_rows(conn: &Connection) -> Result<HashMap<(u32, u32), Vec<VehicleRow>>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT DISTINCT
            v.base_vehicle_id,
            v.sub_model_id,
            v.region_id,
            vtt.transmission_id
        FROM vehicle v
        INNER JOIN vehicle_to_transmission vtt ON v.vehicle_id = vtt.vehicle_id
        "#,
    )?;
    let mut rows = stmt.query([])?;
    let mut map: HashMap<(u32, u32), Vec<VehicleRow>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let bv: u32 = row.get(0)?;
        let tid: u32 = row.get(3)?;
        let entry = VehicleRow {
            sub_model_id: row.get(1)?,
            region_id: row.get(2)?,
        };
        map.entry((bv, tid)).or_default().push(entry);
    }
    Ok(map)
}

fn load_u32_column(conn: &Connection, sql: &str) -> Result<HashSet<u32>> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([])?;
    let mut set = HashSet::new();
    while let Some(row) = rows.next()? {
        let id: u32 = row.get(0)?;
        set.insert(id);
    }
    Ok(set)
}

fn load_u32_pairs(conn: &Connection, sql: &str) -> Result<HashSet<(u32, u32)>> {
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([])?;
    let mut set = HashSet::new();
    while let Some(row) = rows.next()? {
        set.insert((row.get(0)?, row.get(1)?));
    }
    Ok(set)
}

fn table_has_rows(conn: &Connection, table: &str) -> Result<bool> {
    let sql = format!("SELECT 1 FROM {table} LIMIT 1");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    Ok(rows.next()?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_attr_matches_wildcard_when_app_omits() {
        assert!(optional_attr_matches(None, Some(5)));
        assert!(optional_attr_matches(None, None));
        assert!(optional_attr_matches(Some(5), Some(5)));
        assert!(!optional_attr_matches(Some(5), Some(6)));
        assert!(!optional_attr_matches(Some(5), None));
    }

    #[test]
    fn engine_combo_matches_without_submodel_or_region() {
        let combo = EngineCombo {
            sub_model_id: Some(10),
            region_id: Some(20),
            engine_base_id: Some(100),
            engine_designation_id: None,
            engine_vin_id: None,
            valves_id: None,
            fuel_type_id: None,
            aspiration_id: None,
            cylinder_head_type_id: None,
            engine_version_id: None,
        };
        let mut attrs = BTreeMap::new();
        attrs.insert("engine_base_id", Some(100));
        assert!(engine_combo_matches(&combo, &attrs));

        attrs.insert("sub_model_id", Some(99));
        assert!(!engine_combo_matches(&combo, &attrs));
    }
}
