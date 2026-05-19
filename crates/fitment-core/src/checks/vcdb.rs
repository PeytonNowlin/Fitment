use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use fitment_refdb::RefDb;
use std::sync::Arc;

pub struct VcdbBaseVehicleCheck {
    pub db: Arc<RefDb>,
}

impl Check for VcdbBaseVehicleCheck {
    fn name(&self) -> &'static str {
        "vcdb_basevehicle"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut findings = Vec::new();
        for app in apps {
            let Some(bv) = app.base_vehicle_id else {
                continue;
            };
            if !self.db.basevehicle_exists(bv).unwrap_or(false) {
                findings.push(Finding::new(
                    RuleId::vcdb_basevehicle(),
                    Severity::Error,
                    format!("BaseVehicleId {bv} not found in VCdb"),
                    location(file, app),
                ));
            }
        }
        findings
    }
}

pub struct VcdbAttributesCheck {
    pub db: Arc<RefDb>,
}

impl Check for VcdbAttributesCheck {
    fn name(&self) -> &'static str {
        "vcdb_attributes"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        let mut findings = Vec::new();
        for app in apps {
            let Some(bv) = app.base_vehicle_id else {
                continue;
            };
            let attrs = app.vehicle_attributes();
            match self.db.valid_vehicle_combo(bv, &attrs) {
                Ok(true) => {}
                Ok(false) => {
                    findings.push(Finding::new(
                        RuleId::vcdb_attributes(),
                        Severity::Error,
                        format!(
                            "Vehicle attribute combination invalid for BaseVehicleId {bv}"
                        ),
                        location(file, app),
                    ));
                }
                Err(e) => {
                    findings.push(Finding::new(
                        RuleId::vcdb_attributes(),
                        Severity::Error,
                        format!("VCdb query failed: {e}"),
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
