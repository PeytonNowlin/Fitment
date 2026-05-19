use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use std::collections::HashMap;

pub struct DuplicateCheck;

impl Check for DuplicateCheck {
    fn name(&self) -> &'static str {
        "duplicate"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut seen: HashMap<String, &App> = HashMap::new();
        let mut findings = Vec::new();

        for app in apps {
            let key = duplicate_key(app);
            if let Some(first) = seen.get(&key) {
                findings.push(
                    Finding::new(
                        RuleId::duplicate_app(),
                        Severity::Warning,
                        format!(
                            "Duplicate application matches app id '{}'",
                            first.app_id
                        ),
                        location(file, app),
                    )
                    .with_details(serde_json::json!({
                        "duplicate_of": first.app_id,
                        "key": key,
                    })),
                );
            } else {
                seen.insert(key, app);
            }
        }

        findings
    }
}

fn duplicate_key(app: &App) -> String {
    format!(
        "{}|{}|{}|{}|{}|{:?}|{:?}",
        app.part.as_deref().unwrap_or(""),
        app.base_vehicle_id.unwrap_or(0),
        app.part_type_id.unwrap_or(0),
        app.position_id.unwrap_or(0),
        app.action.as_deref().unwrap_or(""),
        app.qualifiers,
        app.notes,
    )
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
