use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use fitment_refdb::RefDb;
use std::sync::Arc;

pub struct PcdbPartTypePositionCheck {
    pub db: Arc<RefDb>,
}

impl Check for PcdbPartTypePositionCheck {
    fn name(&self) -> &'static str {
        "pcdb_parttype_position"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut findings = Vec::new();
        for app in apps {
            if let Some(pt) = app.part_type_id {
                if !self.db.part_type_exists(pt).unwrap_or(false) {
                    findings.push(Finding::new(
                        RuleId::pcdb_parttype_position(),
                        Severity::Error,
                        format!("PartTypeId {pt} not found in PCdb"),
                        location(file, app),
                    ));
                }
            }
            if let (Some(pt), Some(pos)) = (app.part_type_id, app.position_id) {
                if !self
                    .db
                    .position_valid_for_part_type(pt, pos)
                    .unwrap_or(false)
                {
                    findings.push(Finding::new(
                        RuleId::pcdb_parttype_position(),
                        Severity::Error,
                        format!("PositionId {pos} invalid for PartTypeId {pt}"),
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
