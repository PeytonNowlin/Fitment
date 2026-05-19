use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use std::collections::HashMap;

pub struct OverlapCheck;

impl Check for OverlapCheck {
    fn name(&self) -> &'static str {
        "overlap"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut groups: HashMap<String, Vec<&App>> = HashMap::new();

        for app in apps {
            if let Some(key) = app.overlap_group_key() {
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
                        RuleId::overlap(),
                        Severity::Warning,
                        format!(
                            "Overlapping fitment for part '{}' on base vehicle {} and part type {}",
                            app.part.as_deref().unwrap_or("?"),
                            app.base_vehicle_id.unwrap_or(0),
                            app.part_type_id.unwrap_or(0)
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
