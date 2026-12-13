use crate::ValidationReport;
use fitment_core::severity::Severity;
use serde::Serialize;

#[derive(Serialize)]
struct SarifLog {
    #[serde(rename = "$schema")]
    schema: String,
    version: String,
    runs: Vec<SarifRun>,
}

#[derive(Serialize)]
struct SarifRun {
    tool: SarifTool,
    properties: serde_json::Value,
    results: Vec<SarifResult>,
}

#[derive(Serialize)]
struct SarifTool {
    driver: SarifDriver,
}

#[derive(Serialize)]
struct SarifDriver {
    name: String,
    version: String,
    information_uri: String,
    rules: Vec<SarifRule>,
}

#[derive(Serialize)]
struct SarifRule {
    id: String,
    name: String,
    short_description: SarifMessage,
    help_uri: String,
    default_configuration: SarifDefaultConfig,
}

#[derive(Serialize)]
struct SarifMessage {
    text: String,
}

#[derive(Serialize)]
struct SarifDefaultConfig {
    level: String,
}

#[derive(Serialize)]
struct SarifResult {
    rule_id: String,
    level: String,
    message: SarifMessage,
    locations: Vec<SarifLocation>,
}

#[derive(Serialize)]
struct SarifLocation {
    physical_location: SarifPhysicalLocation,
    logical_locations: Vec<SarifLogicalLocation>,
}

#[derive(Serialize)]
struct SarifPhysicalLocation {
    artifact_location: SarifArtifactLocation,
    region: SarifRegion,
}

#[derive(Serialize)]
struct SarifArtifactLocation {
    uri: String,
}

#[derive(Serialize)]
struct SarifRegion {
    start_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_column: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    byte_offset: Option<u64>,
}

#[derive(Serialize)]
struct SarifLogicalLocation {
    name: String,
    kind: String,
}

pub fn format_sarif(report: &ValidationReport) -> anyhow::Result<String> {
    let rules = collect_rules(report);
    let results: Vec<SarifResult> = report
        .findings
        .iter()
        .map(|f| SarifResult {
            rule_id: f.rule_id.0.clone(),
            level: severity_to_level(f.severity).to_string(),
            message: SarifMessage {
                text: f.message.clone(),
            },
            locations: vec![SarifLocation {
                physical_location: SarifPhysicalLocation {
                    artifact_location: SarifArtifactLocation {
                        uri: f.location.file.clone(),
                    },
                    region: SarifRegion {
                        start_line: f.location.line.unwrap_or(1),
                        start_column: f.location.column,
                        byte_offset: f.location.byte_offset,
                    },
                },
                logical_locations: f
                    .location
                    .app_id
                    .as_ref()
                    .map(|id| {
                        vec![SarifLogicalLocation {
                            name: format!("App/{id}"),
                            kind: "aces-app".to_string(),
                        }]
                    })
                    .unwrap_or_default(),
            }],
        })
        .collect();

    let log = SarifLog {
        schema: "https://json.schemastore.org/sarif-2.1.0.json".to_string(),
        version: "2.1.0".to_string(),
        runs: vec![SarifRun {
            tool: SarifTool {
                driver: SarifDriver {
                    name: report.tool.clone(),
                    version: report.version.clone(),
                    information_uri: "https://github.com/PeytonNowlin/Fitment".to_string(),
                    rules,
                },
            },
            properties: serde_json::json!({"coverage":report.coverage}),
            results,
        }],
    };

    Ok(serde_json::to_string_pretty(&log)?)
}

fn collect_rules(report: &ValidationReport) -> Vec<SarifRule> {
    use std::collections::BTreeSet;
    let mut ids: BTreeSet<String> = BTreeSet::new();
    for f in &report.findings {
        ids.insert(f.rule_id.0.clone());
    }
    ids.into_iter()
        .map(fitment_core::rule::RuleId)
        .map(|rule| SarifRule {
            id: rule.0.to_string(),
            name: rule.name().to_string(),
            short_description: SarifMessage {
                text: rule.name().to_string(),
            },
            help_uri: rule.help_uri(),
            default_configuration: SarifDefaultConfig {
                level: severity_to_level(rule.default_severity()).to_string(),
            },
        })
        .collect()
}

fn severity_to_level(sev: Severity) -> &'static str {
    match sev {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}
