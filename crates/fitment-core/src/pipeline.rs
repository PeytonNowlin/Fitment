use crate::check::Check;
use crate::checks::{
    CatalogIndex, PcdbPartTypePositionCheck, QdbQualifierCheck, VcdbAttributesCheck,
    VcdbBaseVehicleCheck,
};
use crate::finding::Finding;
use crate::parser;
use crate::schema;
use crate::severity::Severity;
use crate::summary::{build_summary, suppress_redundant_fit006, ValidationSummary};
use crate::suppress;
use crate::{Coverage, Mode};
use anyhow::Result;
use fitment_refdb::RefDb;
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;

pub struct ValidationOptions {
    pub severity_threshold: Severity,
    pub suppressions: Vec<suppress::Suppression>,
    pub refdb: Option<Arc<RefDb>>,
    pub threads: Option<usize>,
    pub fail_fast: bool,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            severity_threshold: Severity::Warning,
            suppressions: Vec::new(),
            refdb: None,
            threads: None,
            fail_fast: false,
        }
    }
}

pub struct ValidationResult {
    pub coverage: Coverage,
    pub findings: Vec<Finding>,
    pub app_count: usize,
    pub summary: ValidationSummary,
}

pub fn run_validation(
    path: impl AsRef<Path>,
    options: ValidationOptions,
) -> Result<ValidationResult> {
    let path = path.as_ref();
    let file = path.display().to_string();

    if let Some(n) = options.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build_global()
            .ok();
    }

    if let Some(db) = &options.refdb {
        db.require_complete()?;
    }
    let doc = parser::parse_file(path)?;
    let app_count = doc.apps.len();
    let apps = &doc.apps;

    let mut findings = schema::validate_document(&file, &doc);

    if let Some(db) = &options.refdb {
        let meta = db.meta()?;
        findings.extend(schema::validate_refdb_versions(&file, &doc, &meta));
    }

    let stopped = options.fail_fast && findings.iter().any(|f| f.severity == Severity::Error);
    let mode = if options.refdb.is_some() {
        Mode::Enhanced
    } else {
        Mode::Basic
    };
    let mut coverage = Coverage::new(
        mode,
        doc.aces_version.clone().or(doc.header.aces_version.clone()),
        stopped,
    );
    let mut index = CatalogIndex::default();
    if !stopped {
        index.check(&file, apps, &mut findings);
        let mut checks: Vec<Box<dyn Check>> = Vec::new();

        if let Some(db) = options.refdb.clone() {
            let lookup = Arc::new(db.load_lookup()?);
            anyhow::ensure!(lookup.has_transmissions() || !apps.iter().any(|app| app.transmission_id.is_some()),
                "This catalog includes transmissions. Replace Vehicles with a set containing VehicleToTransmission.txt or run Basic instead.");
            checks.push(Box::new(VcdbBaseVehicleCheck {
                lookup: lookup.clone(),
            }));
            checks.push(Box::new(VcdbAttributesCheck {
                lookup: lookup.clone(),
            }));
            checks.push(Box::new(PcdbPartTypePositionCheck {
                lookup: lookup.clone(),
            }));
            checks.push(Box::new(QdbQualifierCheck { lookup }));
        }

        let check_findings: Vec<Vec<Finding>> = checks
            .par_iter()
            .map(|check| check.run(&file, apps))
            .collect();

        for batch in check_findings {
            findings.extend(batch);
        }
    }

    let suppressed_fit006 = suppress_redundant_fit006(&mut findings);
    let collapsed_overlap_cluster = index.collapsed;

    let total = findings.len();
    findings = suppress::apply_suppressions(findings, &options.suppressions);
    coverage.suppressed = total - findings.len();
    let remaining = findings.len();

    findings.retain(|f| f.severity.meets_threshold(options.severity_threshold));

    coverage.filtered = remaining - findings.len();
    findings.sort_by(|a, b| {
        a.location
            .line
            .cmp(&b.location.line)
            .then_with(|| a.rule_id.0.cmp(&b.rule_id.0))
    });

    for finding in &mut findings {
        finding.associate(apps);
    }
    let summary = build_summary(&findings, suppressed_fit006, collapsed_overlap_cluster);

    Ok(ValidationResult {
        coverage,
        findings,
        app_count,
        summary,
    })
}
