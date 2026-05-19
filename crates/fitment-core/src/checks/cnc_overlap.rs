use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use std::collections::HashMap;

/// Configuration Notes Conflict: overlapping apps with identical qualifier sets.
pub struct CncOverlapCheck;

impl Check for CncOverlapCheck {
    fn name(&self) -> &'static str {
        "cnc_overlap"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut groups: HashMap<String, Vec<&App>> = HashMap::new();

        for app in apps {
            if let Some(key) = app.cnc_group_key() {
                groups.entry(key).or_default().push(app);
            }
        }

        let mut findings = Vec::new();
        for (_key, group) in groups {
            if group.len() < 2 {
                continue;
            }
            for app in &group[1..] {
                findings.push(
                    Finding::new(
                        RuleId::cnc_overlap(),
                        Severity::Warning,
                        format!(
                            "CNC overlap: conflicting qualifier configuration for app '{}'",
                            group[0].app_id
                        ),
                        location(file, app),
                    )
                    .with_details(serde_json::json!({
                        "related_app_id": group[0].app_id,
                    })),
                );
            }
        }

        findings
    }
}

fn location(file: &str, app: &App) -> Location {
    Location {
        file: file.to_string(),
        line: Some(app.location.line),
        column: Some(app.location.column),
        app_id: Some(app.app_id.clone()),
        byte_offset: Some(app.location.byte_offset),
    }
}
