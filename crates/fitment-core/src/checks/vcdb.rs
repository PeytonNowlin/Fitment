use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::App;
use crate::rule::RuleId;
use crate::severity::Severity;
use fitment_refdb::RefDbLookup;
use std::sync::Arc;

pub struct VcdbBaseVehicleCheck {
    pub lookup: Arc<RefDbLookup>,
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
            if !self.lookup.basevehicle_exists(bv) {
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
    pub lookup: Arc<RefDbLookup>,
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
            let attrs: std::collections::BTreeMap<_, _> = app
                .vehicle_fields()
                .into_iter()
                .filter(|(_, v)| v.is_some())
                .collect();
            if attrs.is_empty() && self.lookup.basevehicle_exists(bv) {
                continue;
            }
            if !self.lookup.valid_vehicle_combo(bv, &attrs) {
                let options = attrs
                    .iter()
                    .filter_map(|(key, value)| {
                        value.map(|id| {
                            format!("{} {id}", key.trim_end_matches("_id").replace('_', " "))
                        })
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let message = if options.is_empty() {
                    format!("Vehicle attribute combination invalid for BaseVehicleId {bv}")
                } else {
                    format!("BaseVehicleId {bv} has no matching configuration for {options}")
                };
                findings.push(Finding::new(
                    RuleId::vcdb_attributes(),
                    Severity::Error,
                    message,
                    location(file, app),
                ));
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
