use anyhow::Result;
use duckdb::Connection;
use std::collections::BTreeMap;

pub fn basevehicle_exists(conn: &Connection, id: u32) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT 1 FROM base_vehicle WHERE base_vehicle_id = ? LIMIT 1")?;
    let mut rows = stmt.query([id])?;
    Ok(rows.next()?.is_some())
}

pub fn valid_vehicle_combo(
    conn: &Connection,
    base_vehicle_id: u32,
    attrs: &BTreeMap<&str, Option<u32>>,
) -> Result<bool> {
    if !basevehicle_exists(conn, base_vehicle_id)? {
        return Ok(false);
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
        return valid_engine_combo(conn, base_vehicle_id, attrs);
    }

    if let Some(tid) = transmission_id {
        return valid_transmission_combo(conn, base_vehicle_id, attrs, tid);
    }

    valid_base_vehicle_attrs(conn, base_vehicle_id, attrs)
}

fn valid_base_vehicle_attrs(
    conn: &Connection,
    base_vehicle_id: u32,
    attrs: &BTreeMap<&str, Option<u32>>,
) -> Result<bool> {
    let sub_model_id = attrs.get("sub_model_id").and_then(|v| *v);
    let region_id = attrs.get("region_id").and_then(|v| *v);

    if sub_model_id.is_none() && region_id.is_none() {
        return Ok(true);
    }

    let mut sql = String::from("SELECT 1 FROM vehicle WHERE base_vehicle_id = ?");
    let mut params: Vec<u32> = vec![base_vehicle_id];

    if let Some(id) = sub_model_id {
        sql.push_str(" AND sub_model_id = ?");
        params.push(id);
    }
    if let Some(id) = region_id {
        sql.push_str(" AND region_id = ?");
        params.push(id);
    }
    sql.push_str(" LIMIT 1");

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn duckdb::ToSql> =
        params.iter().map(|p| p as &dyn duckdb::ToSql).collect();
    let mut rows = stmt.query(param_refs.as_slice())?;
    Ok(rows.next()?.is_some())
}

fn valid_engine_combo(
    conn: &Connection,
    base_vehicle_id: u32,
    attrs: &BTreeMap<&str, Option<u32>>,
) -> Result<bool> {
    let mut sql = String::from(
        r#"
        SELECT 1
        FROM vehicle v
        JOIN vehicle_to_engine_config vtec ON v.vehicle_id = vtec.vehicle_id
        JOIN engine_config ec ON ec.engine_config_id = vtec.engine_config_id
        WHERE v.base_vehicle_id = ?
        "#,
    );
    let mut params: Vec<u32> = vec![base_vehicle_id];

    if let Some(id) = attrs.get("sub_model_id").and_then(|v| *v) {
        sql.push_str(" AND v.sub_model_id = ?");
        params.push(id);
    }
    if let Some(id) = attrs.get("region_id").and_then(|v| *v) {
        sql.push_str(" AND v.region_id = ?");
        params.push(id);
    }

    let engine_cols = [
        ("engine_base_id", "ec.engine_base_id"),
        ("engine_designation_id", "ec.engine_designation_id"),
        ("engine_vin_id", "ec.engine_vin_id"),
        ("valves_id", "ec.valves_id"),
        ("fuel_type_id", "ec.fuel_type_id"),
        ("aspiration_id", "ec.aspiration_id"),
        ("cylinder_head_type_id", "ec.cylinder_head_type_id"),
        ("engine_version_id", "ec.engine_version_id"),
    ];

    for (attr, col) in engine_cols {
        if let Some(id) = attrs.get(attr).and_then(|v| *v) {
            sql.push_str(&format!(" AND {col} = ?"));
            params.push(id);
        }
    }

    sql.push_str(" LIMIT 1");

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn duckdb::ToSql> =
        params.iter().map(|p| p as &dyn duckdb::ToSql).collect();
    let mut rows = stmt.query(param_refs.as_slice())?;
    Ok(rows.next()?.is_some())
}

fn valid_transmission_combo(
    conn: &Connection,
    base_vehicle_id: u32,
    attrs: &BTreeMap<&str, Option<u32>>,
    transmission_id: u32,
) -> Result<bool> {
    let mut sql = String::from(
        r#"
        SELECT 1
        FROM vehicle v
        JOIN vehicle_to_transmission vtt ON v.vehicle_id = vtt.vehicle_id
        WHERE v.base_vehicle_id = ? AND vtt.transmission_id = ?
        "#,
    );
    let mut params = vec![base_vehicle_id, transmission_id];

    if let Some(id) = attrs.get("sub_model_id").and_then(|v| *v) {
        sql.push_str(" AND v.sub_model_id = ?");
        params.push(id);
    }
    if let Some(id) = attrs.get("region_id").and_then(|v| *v) {
        sql.push_str(" AND v.region_id = ?");
        params.push(id);
    }
    sql.push_str(" LIMIT 1");

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn duckdb::ToSql> =
        params.iter().map(|p| p as &dyn duckdb::ToSql).collect();
    let mut rows = stmt.query(param_refs.as_slice())?;
    Ok(rows.next()?.is_some())
}

pub fn part_type_exists(conn: &Connection, id: u32) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT 1 FROM part_type WHERE part_type_id = ? LIMIT 1")?;
    let mut rows = stmt.query([id])?;
    Ok(rows.next()?.is_some())
}

pub fn position_valid_for_part_type(
    conn: &Connection,
    part_type_id: u32,
    position_id: u32,
) -> Result<bool> {
    let mut stmt = conn.prepare(
        "SELECT 1 FROM part_type_position WHERE part_type_id = ? AND position_id = ? LIMIT 1",
    )?;
    let mut rows = stmt.query([part_type_id, position_id])?;
    if rows.next()?.is_some() {
        return Ok(true);
    }

    // Fallback: position exists in PCdb Positions when CodeMaster pair is missing.
    let mut stmt = conn.prepare("SELECT 1 FROM position WHERE position_id = ? LIMIT 1")?;
    let mut rows = stmt.query([position_id])?;
    Ok(rows.next()?.is_some())
}

pub fn qualifier_exists(conn: &Connection, id: u32) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT 1 FROM qualifier WHERE qualifier_id = ? LIMIT 1")?;
    let mut rows = stmt.query([id])?;
    Ok(rows.next()?.is_some())
}

pub fn read_meta(conn: &Connection) -> Result<std::collections::BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM meta")?;
    let mut rows = stmt.query([])?;
    let mut map = std::collections::BTreeMap::new();
    while let Some(row) = rows.next()? {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        map.insert(key, value);
    }
    Ok(map)
}
