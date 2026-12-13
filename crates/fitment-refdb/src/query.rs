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

    if attrs.get("brake_type_id").is_some_and(Option::is_some) {
        return Ok(false);
    }
    let equipment = crate::equipment::Requested::from_attributes(attrs);
    if !equipment.is_empty() && !crate::equipment::table_exists(conn)? {
        return Ok(false);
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
    let mut sql = String::from("SELECT 1 FROM vehicle v WHERE v.base_vehicle_id=?");
    let mut params = vec![base_vehicle_id];
    for (field, column) in [
        ("sub_model_id", "v.sub_model_id"),
        ("region_id", "v.region_id"),
    ] {
        if let Some(Some(value)) = attrs.get(field) {
            sql.push_str(&format!(" AND {column}=?"));
            params.push(*value);
        }
    }
    if let Some(Some(id)) = attrs.get("transmission_id") {
        sql.push_str(" AND EXISTS (SELECT 1 FROM vehicle_to_transmission t WHERE t.vehicle_id=v.vehicle_id AND t.transmission_id=?)");
        params.push(*id);
    }
    if engine_cols
        .iter()
        .any(|(key, _)| attrs.get(key).is_some_and(Option::is_some))
    {
        sql.push_str(" AND EXISTS (SELECT 1 FROM vehicle_to_engine_config l JOIN engine_config ec USING(engine_config_id) WHERE l.vehicle_id=v.vehicle_id");
        for (field, column) in engine_cols {
            if let Some(Some(id)) = attrs.get(field) {
                sql.push_str(&format!(" AND {column}=?"));
                params.push(*id);
            }
        }
        sql.push(')');
    }
    equipment.append_conditions(&mut sql, &mut params);
    if params.len() == 1 {
        return Ok(true);
    }
    sql.push_str(" LIMIT 1");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(duckdb::params_from_iter(params))?;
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
