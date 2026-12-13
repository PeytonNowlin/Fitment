use crate::finding::Finding;
use crate::rule::RuleId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationSummary {
    pub by_rule: BTreeMap<String, usize>,
    pub unique_apps_by_rule: BTreeMap<String, usize>,
    pub suppressed_fit006: usize,
    #[serde(default)]
    pub collapsed_overlap_cluster: usize,
}

pub fn suppress_redundant_fit006(findings: &mut Vec<Finding>) -> usize {
    let fit005_apps: HashSet<(String, Option<u64>)> = findings
        .iter()
        .filter(|f| f.rule_id == RuleId::vcdb_basevehicle())
        .filter_map(|f| {
            f.location
                .app_id
                .clone()
                .map(|id| (id, f.location.byte_offset))
        })
        .collect();

    let mut suppressed = 0;
    findings.retain(|f| {
        if f.rule_id != RuleId::vcdb_attributes() {
            return true;
        }
        let Some(app_id) = f.location.app_id.as_ref() else {
            return true;
        };
        if fit005_apps.contains(&(app_id.clone(), f.location.byte_offset)) {
            suppressed += 1;
            false
        } else {
            true
        }
    });
    suppressed
}

pub fn build_summary(
    findings: &[Finding],
    suppressed_fit006: usize,
    collapsed_overlap_cluster: usize,
) -> ValidationSummary {
    let mut by_rule: BTreeMap<String, usize> = BTreeMap::new();
    let mut apps_per_rule: BTreeMap<String, HashSet<String>> = BTreeMap::new();

    for f in findings {
        *by_rule.entry(f.rule_id.0.clone()).or_default() += 1;
        if let Some(app_id) = &f.location.app_id {
            apps_per_rule
                .entry(f.rule_id.0.clone())
                .or_default()
                .insert(app_id.clone());
        }
    }

    let unique_apps_by_rule = apps_per_rule
        .into_iter()
        .map(|(rule, apps)| (rule, apps.len()))
        .collect();

    ValidationSummary {
        by_rule,
        unique_apps_by_rule,
        suppressed_fit006,
        collapsed_overlap_cluster,
    }
}

/// FIT002 (duplicate) ⊂ FIT004 (CNC overlap) ⊂ FIT003 (overlap). A real-world
/// file with N duplicate apps therefore emits ~3N findings on the same app
/// ids. This collapses each cluster into the most specific finding and
/// annotates `details.also_triggers` with the suppressed rule IDs so the
/// information is preserved and a single `.fitment-ignore` entry silences the
/// cluster.
pub fn collapse_overlap_cluster(findings: &mut Vec<Finding>) -> usize {
    let cluster_rules = [
        RuleId::duplicate_app(),
        RuleId::cnc_overlap(),
        RuleId::overlap(),
    ];

    // Group cluster findings by app_id and pick the most specific (lowest index).
    let mut by_app: HashMap<String, (usize, usize)> = HashMap::new();
    let mut also: HashMap<String, Vec<String>> = HashMap::new();
    for (idx, f) in findings.iter().enumerate() {
        let Some(rank) = cluster_rules.iter().position(|r| r == &f.rule_id) else {
            continue;
        };
        let Some(app_id) = f.location.app_id.clone() else {
            continue;
        };
        let entry = by_app.entry(app_id.clone()).or_insert((rank, idx));
        if rank < entry.0 {
            also.entry(app_id.clone())
                .or_default()
                .push(findings[entry.1].rule_id.0.clone());
            *entry = (rank, idx);
        } else if rank > entry.0 {
            also.entry(app_id).or_default().push(f.rule_id.0.clone());
        }
    }

    let mut collapsed = 0;
    let mut new_findings: Vec<Finding> = Vec::with_capacity(findings.len());
    for (idx, mut f) in findings.drain(..).enumerate() {
        if !cluster_rules.contains(&f.rule_id) {
            new_findings.push(f);
            continue;
        }
        let Some(app_id) = f.location.app_id.clone() else {
            new_findings.push(f);
            continue;
        };
        if by_app.get(&app_id).map(|(_, primary)| *primary) != Some(idx) {
            collapsed += 1;
            continue;
        }
        if let Some(others) = also.get(&app_id) {
            let mut sorted = others.clone();
            sorted.sort();
            sorted.dedup();
            f.message = format!("{} (also triggers {})", f.message, sorted.join(", "));
            let mut details = f.details.take().unwrap_or_else(|| serde_json::json!({}));
            if let Some(obj) = details.as_object_mut() {
                obj.insert(
                    "also_triggers".to_string(),
                    serde_json::Value::Array(
                        sorted.into_iter().map(serde_json::Value::String).collect(),
                    ),
                );
            }
            f.details = Some(details);
        }
        new_findings.push(f);
    }
    *findings = new_findings;
    collapsed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::{Finding, Location};
    use crate::severity::Severity;

    fn finding(rule: RuleId, app_id: &str) -> Finding {
        Finding::new(
            rule,
            Severity::Error,
            "test",
            Location {
                file: "f.xml".into(),
                line: Some(1),
                column: None,
                app_id: Some(app_id.into()),
                byte_offset: None,
            },
        )
    }

    #[test]
    fn drops_fit006_when_fit005_on_same_app() {
        let mut findings = vec![
            finding(RuleId::vcdb_basevehicle(), "1"),
            finding(RuleId::vcdb_attributes(), "1"),
            finding(RuleId::vcdb_attributes(), "2"),
        ];
        assert_eq!(suppress_redundant_fit006(&mut findings), 1);
        assert_eq!(findings.len(), 2);
        assert!(!findings
            .iter()
            .any(|f| f.rule_id == RuleId::vcdb_attributes()
                && f.location.app_id.as_deref() == Some("1")));
    }

    #[test]
    fn collapses_duplicate_overlap_cnc_into_fit002() {
        let mut findings = vec![
            finding(RuleId::overlap(), "10"),
            finding(RuleId::cnc_overlap(), "10"),
            finding(RuleId::duplicate_app(), "10"),
            finding(RuleId::overlap(), "20"),
        ];
        let collapsed = collapse_overlap_cluster(&mut findings);
        assert_eq!(collapsed, 2);
        assert_eq!(findings.len(), 2);

        let kept = findings
            .iter()
            .find(|f| f.location.app_id.as_deref() == Some("10"))
            .unwrap();
        assert_eq!(kept.rule_id, RuleId::duplicate_app());
        let also = kept
            .details
            .as_ref()
            .and_then(|v| v.get("also_triggers"))
            .and_then(|v| v.as_array())
            .unwrap();
        let names: Vec<&str> = also.iter().filter_map(|v| v.as_str()).collect();
        assert!(names.contains(&"FIT003"));
        assert!(names.contains(&"FIT004"));
        assert!(kept.message.contains("FIT003"));
    }

    #[test]
    fn collapses_overlap_to_cnc_when_no_duplicate() {
        let mut findings = vec![
            finding(RuleId::overlap(), "10"),
            finding(RuleId::cnc_overlap(), "10"),
        ];
        let collapsed = collapse_overlap_cluster(&mut findings);
        assert_eq!(collapsed, 1);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule_id, RuleId::cnc_overlap());
    }
}
