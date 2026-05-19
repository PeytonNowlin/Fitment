use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use fitment_refdb::RefDbLookup;
use std::sync::Arc;

pub struct QdbQualifierCheck {
    pub lookup: Arc<RefDbLookup>,
}

impl Check for QdbQualifierCheck {
    fn name(&self) -> &'static str {
        "qdb_qualifier"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut findings = Vec::new();
        for app in apps {
            for q in &app.qualifiers {
                if !self.lookup.qualifier_exists(q.qualifier_id) {
                    findings.push(Finding::new(
                        RuleId::qdb_qualifier(),
                        Severity::Error,
                        format!("QualifierId {} not found in Qdb", q.qualifier_id),
                        location(file, app),
                    ));
                }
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
