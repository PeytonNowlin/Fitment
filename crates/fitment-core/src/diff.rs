use crate::model::App;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiffChange {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffEntry {
    pub change: DiffChange,
    pub identity_key: String,
    pub app_id: String,
    pub part: Option<String>,
    pub base_vehicle_id: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiffResult {
    pub added: Vec<DiffEntry>,
    pub removed: Vec<DiffEntry>,
    pub modified: Vec<DiffEntry>,
}

pub fn diff_apps(old: &[App], new: &[App]) -> DiffResult {
    let old_map: BTreeMap<String, &App> = old.iter().map(|a| (a.identity_key(), a)).collect();
    let new_map: BTreeMap<String, &App> = new.iter().map(|a| (a.identity_key(), a)).collect();

    let old_keys: BTreeSet<_> = old_map.keys().cloned().collect();
    let new_keys: BTreeSet<_> = new_map.keys().cloned().collect();

    let mut result = DiffResult::default();

    for key in new_keys.difference(&old_keys) {
        let app = new_map[key];
        result.added.push(entry(DiffChange::Added, key, app));
    }

    for key in old_keys.difference(&new_keys) {
        let app = old_map[key];
        result.removed.push(entry(DiffChange::Removed, key, app));
    }

    for key in old_keys.intersection(&new_keys) {
        let old_app = old_map[key];
        let new_app = new_map[key];
        if old_app.app_id != new_app.app_id
            || serde_json::to_string(old_app).ok() != serde_json::to_string(new_app).ok()
        {
            result
                .modified
                .push(entry(DiffChange::Modified, key, new_app));
        }
    }

    result
}

fn entry(change: DiffChange, key: &str, app: &App) -> DiffEntry {
    DiffEntry {
        change,
        identity_key: key.to_string(),
        app_id: app.app_id.clone(),
        part: app.part.clone(),
        base_vehicle_id: app.base_vehicle_id,
    }
}
