use crate::finding::Finding;
use crate::rule::RuleId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationSummary {
    pub by_rule: BTreeMap<String, usize>,
    pub unique_apps_by_rule: BTreeMap<String, usize>,
    pub suppressed_fit006: usize,
}

pub fn suppress_redundant_fit006(findings: &mut Vec<Finding>) -> usize {
    let fit005_apps: HashSet<String> = findings
        .iter()
        .filter(|f| f.rule_id == RuleId::vcdb_basevehicle())
        .filter_map(|f| f.location.app_id.clone())
        .collect();

    let mut suppressed = 0;
    findings.retain(|f| {
        if f.rule_id != RuleId::vcdb_attributes() {
            return true;
        }
        let Some(app_id) = f.location.app_id.as_ref() else {
            return true;
        };
        if fit005_apps.contains(app_id) {
            suppressed += 1;
            false
        } else {
            true
        }
    });
    suppressed
}

pub fn build_summary(findings: &[Finding], suppressed_fit006: usize) -> ValidationSummary {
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
    }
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
}
