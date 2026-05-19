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

    let has_attrs = attrs.values().any(|v| v.is_some());
    if !has_attrs {
        return Ok(true);
    }

    let mut sql =
        String::from("SELECT 1 FROM vehicle WHERE base_vehicle_id = ?");
    let mut params: Vec<Option<u32>> = vec![Some(base_vehicle_id)];

    for (col, val) in attrs {
        if let Some(id) = val {
            sql.push_str(&format!(" AND {col} = ?"));
            params.push(Some(*id));
        }
    }
    sql.push_str(" LIMIT 1");

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn duckdb::ToSql> = params
        .iter()
        .map(|p| p as &dyn duckdb::ToSql)
        .collect();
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
    Ok(rows.next()?.is_some())
}

pub fn qualifier_exists(conn: &Connection, id: u32) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT 1 FROM qualifier WHERE qualifier_id = ? LIMIT 1")?;
    let mut rows = stmt.query([id])?;
    Ok(rows.next()?.is_some())
}

pub fn read_meta(conn: &Connection) -> Result<BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM meta")?;
    let mut rows = stmt.query([])?;
    let mut map = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        map.insert(key, value);
    }
    Ok(map)
}
