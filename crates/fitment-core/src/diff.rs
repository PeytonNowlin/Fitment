use crate::model::App;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed_fields: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiffResult {
    pub added: Vec<DiffEntry>,
    pub removed: Vec<DiffEntry>,
    pub modified: Vec<DiffEntry>,
}

// Compare structured keys. A separator in a part number or qualifier text
// must never cause two unrelated records to share a bucket.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Identity<'a> {
    part: Option<&'a str>,
    base: Option<u32>,
    part_type: Option<u32>,
    position: Option<u32>,
    qualifiers: Vec<&'a crate::model::QualifierRef>,
}

impl<'a> From<&'a App> for Identity<'a> {
    fn from(app: &'a App) -> Self {
        let mut qualifiers: Vec<_> = app.qualifiers.iter().collect();
        qualifiers.sort_unstable();
        Self {
            part: app.part.as_deref(),
            base: app.base_vehicle_id,
            part_type: app.part_type_id,
            position: app.position_id,
            qualifiers,
        }
    }
}

#[derive(Default)]
struct Variants<'a> {
    before: Vec<&'a App>,
    after: Vec<&'a App>,
}

pub fn diff_apps(old: &[App], new: &[App]) -> DiffResult {
    let mut buckets: BTreeMap<Identity, Variants> = BTreeMap::new();
    for app in old {
        buckets.entry(app.into()).or_default().before.push(app);
    }
    for app in new {
        buckets.entry(app.into()).or_default().after.push(app);
    }
    let mut result = DiffResult::default();
    for (_, variants) in buckets {
        match (variants.before.as_slice(), variants.after.as_slice()) {
            ([a], [b]) => compare(a, b, &mut result),
            ([], after) => result
                .added
                .extend(after.iter().map(|app| entry(DiffChange::Added, app))),
            (before, []) => result
                .removed
                .extend(before.iter().map(|app| entry(DiffChange::Removed, app))),
            _ => compare_variants(variants, &mut result),
        }
    }
    result
}

// A shared identity may describe several engines. Match stable IDs before
// pairing renumbered records, retaining every surplus copy on either side.
fn compare_variants(variants: Variants<'_>, result: &mut DiffResult) {
    let mut by_id: BTreeMap<&str, Variants> = BTreeMap::new();
    for app in variants.before {
        by_id.entry(&app.app_id).or_default().before.push(app);
    }
    for app in variants.after {
        by_id.entry(&app.app_id).or_default().after.push(app);
    }
    let mut old = Vec::new();
    let mut new = Vec::new();
    for (_, mut same_id) in by_id {
        // Exact copies can occur even when a supplier repeats an ID.
        if same_id.before.len() > 1 || same_id.after.len() > 1 {
            same_id.before.retain(|a| {
                if let Some(i) = same_id.after.iter().position(|b| changes(a, b).is_empty()) {
                    same_id.after.remove(i);
                    false
                } else {
                    true
                }
            });
        }
        let n = same_id.before.len().min(same_id.after.len());
        for (a, b) in same_id.before.drain(..n).zip(same_id.after.drain(..n)) {
            compare(a, b, result);
        }
        old.extend(same_id.before);
        new.extend(same_id.after);
    }
    let n = old.len().min(new.len());
    for (a, b) in old.drain(..n).zip(new.drain(..n)) {
        compare(a, b, result);
    }
    result
        .removed
        .extend(old.into_iter().map(|a| entry(DiffChange::Removed, a)));
    result
        .added
        .extend(new.into_iter().map(|a| entry(DiffChange::Added, a)));
}

fn changes(a: &App, b: &App) -> Vec<String> {
    let mut fields = Vec::new();
    for (different, label) in [
        (a.app_id != b.app_id, "Application ID"),
        (a.action != b.action, "Action"),
        (a.quantity != b.quantity, "Quantity"),
        (a.brand_aaia_id != b.brand_aaia_id, "Brand ID"),
        (a.brand_label != b.brand_label, "Brand"),
        (a.notes != b.notes, "Notes"),
        (
            a.invalid_fields != b.invalid_fields || a.unrecognized != b.unrecognized,
            "Unrecognized fields",
        ),
    ] {
        if different {
            fields.push(label.to_owned());
        }
    }
    for ((label, left), (_, right)) in a.vehicle_fields().into_iter().zip(b.vehicle_fields()) {
        if left != right {
            let mut name = label.trim_end_matches("_id").replace('_', " ");
            name[0..1].make_ascii_uppercase();
            fields.push(name);
        }
    }
    fields
}

fn compare(old: &App, new: &App, result: &mut DiffResult) {
    let fields = changes(old, new);
    if !fields.is_empty() {
        let mut change = entry(DiffChange::Modified, new);
        change.changed_fields = fields;
        result.modified.push(change);
    }
}

fn entry(change: DiffChange, app: &App) -> DiffEntry {
    DiffEntry {
        change,
        identity_key: app.identity_key(),
        app_id: app.app_id.clone(),
        part: app.part.clone(),
        base_vehicle_id: app.base_vehicle_id,
        changed_fields: Vec::new(),
    }
}
