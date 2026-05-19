use anyhow::Result;
use duckdb::Connection;
use std::collections::{BTreeMap, HashSet};

/// In-memory sets loaded once for O(1) refdb validation over large ACES files.
pub struct RefDbLookup {
    pub base_vehicles: HashSet<u32>,
    pub part_types: HashSet<u32>,
    pub part_type_positions: HashSet<(u32, u32)>,
    pub positions: HashSet<u32>,
    pub qualifiers: HashSet<u32>,
    simple_vehicles: HashSet<String>,
    engine_combos: HashSet<String>,
    transmission_combos: HashSet<String>,
    has_engine_data: bool,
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

    let simple_vehicles = load_string_keys(
        conn,
        r#"
        SELECT DISTINCT
            base_vehicle_id,
            sub_model_id,
            region_id
        FROM vehicle
        "#,
        |row| {
            let bv: u32 = row.get(0)?;
            let sm: Option<u32> = row.get(1)?;
            let reg: Option<u32> = row.get(2)?;
            Ok(vehicle_key(bv, sm, reg))
        },
    )?;
    eprintln!("  vehicle submodel/region combos: {}", simple_vehicles.len());

    let has_engine_data = table_has_rows(conn, "engine_config")?;
    let engine_combos = if has_engine_data {
        load_string_keys(
            conn,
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
            |row| {
                Ok(engine_key(
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                ))
            },
        )?
    } else {
        HashSet::new()
    };
    eprintln!("  engine combos: {}", engine_combos.len());

    let has_transmission_data = table_has_rows(conn, "vehicle_to_transmission")?;
    let transmission_combos = if has_transmission_data {
        load_string_keys(
            conn,
            r#"
            SELECT DISTINCT
                v.base_vehicle_id,
                v.sub_model_id,
                v.region_id,
                vtt.transmission_id
            FROM vehicle v
            INNER JOIN vehicle_to_transmission vtt ON v.vehicle_id = vtt.vehicle_id
            "#,
            |row| {
                Ok(transmission_key(
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                ))
            },
        )?
    } else {
        HashSet::new()
    };
    eprintln!("  transmission combos: {}", transmission_combos.len());

    Ok(RefDbLookup {
        base_vehicles,
        part_types,
        part_type_positions,
        positions,
        qualifiers,
        simple_vehicles,
        engine_combos,
        transmission_combos,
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
            return self.engine_combos.contains(&engine_key_from_attrs(
                base_vehicle_id,
                attrs,
            ));
        }

        if let Some(tid) = transmission_id {
            if self.transmission_combos.is_empty() {
                return false;
            }
            return self.transmission_combos.contains(&transmission_key(
                base_vehicle_id,
                attrs.get("sub_model_id").and_then(|v| *v),
                attrs.get("region_id").and_then(|v| *v),
                Some(tid),
            ));
        }

        let sub_model_id = attrs.get("sub_model_id").and_then(|v| *v);
        let region_id = attrs.get("region_id").and_then(|v| *v);
        if sub_model_id.is_none() && region_id.is_none() {
            return true;
        }
        self.simple_vehicles
            .contains(&vehicle_key(base_vehicle_id, sub_model_id, region_id))
    }
}

fn vehicle_key(bv: u32, sm: Option<u32>, reg: Option<u32>) -> String {
    format!("{bv}|{}|{}", opt_id(sm), opt_id(reg))
}

#[allow(clippy::too_many_arguments)]
fn engine_key(
    bv: u32,
    sm: Option<u32>,
    reg: Option<u32>,
    eb: Option<u32>,
    ed: Option<u32>,
    ev: Option<u32>,
    valves: Option<u32>,
    fuel: Option<u32>,
    asp: Option<u32>,
    cht: Option<u32>,
    ever: Option<u32>,
) -> String {
    format!(
        "{bv}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        opt_id(sm),
        opt_id(reg),
        opt_id(eb),
        opt_id(ed),
        opt_id(ev),
        opt_id(valves),
        opt_id(fuel),
        opt_id(asp),
        opt_id(cht),
        opt_id(ever),
    )
}

fn engine_key_from_attrs(bv: u32, attrs: &BTreeMap<&str, Option<u32>>) -> String {
    engine_key(
        bv,
        attrs.get("sub_model_id").and_then(|v| *v),
        attrs.get("region_id").and_then(|v| *v),
        attrs.get("engine_base_id").and_then(|v| *v),
        attrs.get("engine_designation_id").and_then(|v| *v),
        attrs.get("engine_vin_id").and_then(|v| *v),
        attrs.get("valves_id").and_then(|v| *v),
        attrs.get("fuel_type_id").and_then(|v| *v),
        attrs.get("aspiration_id").and_then(|v| *v),
        attrs.get("cylinder_head_type_id").and_then(|v| *v),
        attrs.get("engine_version_id").and_then(|v| *v),
    )
}

fn transmission_key(bv: u32, sm: Option<u32>, reg: Option<u32>, tid: Option<u32>) -> String {
    format!("{bv}|{}|{}|{}", opt_id(sm), opt_id(reg), opt_id(tid))
}

fn opt_id(v: Option<u32>) -> String {
    v.map(|n| n.to_string()).unwrap_or_default()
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

fn load_string_keys<F>(conn: &Connection, sql: &str, mut f: F) -> Result<HashSet<String>>
where
    F: FnMut(&duckdb::Row) -> Result<String>,
{
    let mut stmt = conn.prepare(sql)?;
    let mut rows = stmt.query([])?;
    let mut set = HashSet::new();
    while let Some(row) = rows.next()? {
        set.insert(f(row)?);
    }
    Ok(set)
}

fn table_has_rows(conn: &Connection, table: &str) -> Result<bool> {
    let sql = format!("SELECT 1 FROM {table} LIMIT 1");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    Ok(rows.next()?.is_some())
}
