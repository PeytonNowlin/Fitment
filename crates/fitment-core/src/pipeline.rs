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

#[derive(Debug, Copy, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Preparing,
    References,
    Checking,
    Organizing,
}

#[derive(Debug, Copy, Clone, serde::Serialize)]
pub struct Progress {
    pub stage: Stage,
    pub applications: usize,
    pub percent: Option<u8>,
}

pub fn run_validation(
    path: impl AsRef<Path>,
    options: ValidationOptions,
) -> Result<ValidationResult> {
    run_validation_with_progress(path, options, |_| Ok(()))
}

/// Returning an error from the observer discards the run, including any partial findings.
pub fn run_validation_with_progress(
    path: impl AsRef<Path>,
    options: ValidationOptions,
    mut progress: impl FnMut(Progress) -> Result<()>,
) -> Result<ValidationResult> {
    let path = path.as_ref();
    let file = path.display().to_string();
    progress(Progress {
        stage: Stage::Preparing,
        applications: 0,
        percent: None,
    })?;
    let size = path.metadata()?.len().max(1);
    let mode = if options.refdb.is_some() {
        Mode::Enhanced
    } else {
        Mode::Basic
    };
    let data = options
        .refdb
        .as_ref()
        .map(|db| db.require_complete())
        .transpose()?
        .unwrap_or_default();

    // Fail-fast is explicitly a structural preflight. Defer loading the reference
    // index and all catalog-wide work until that pass succeeds.
    let mut checks = BatchChecks::default();
    if !options.fail_fast {
        checks.prepare(&options, &mut progress)?;
    }
    let mut findings = Vec::new();
    let mut count = 0;
    let mut doc = parser::parse_stream(path, |batch, bytes| {
        progress(Progress {
            stage: Stage::Checking,
            applications: count + batch.apps.len(),
            percent: Some((bytes.saturating_mul(100) / size).min(99) as u8),
        })?;
        if !options.fail_fast {
            checks.process(&file, batch, &mut findings)?;
            count += batch.apps.len();
            batch.apps.clear();
            batch.parse_warnings.clear();
        }
        Ok(())
    })?;
    count += doc.apps.len();
    // Short catalogs and the final partial batch never hit a streaming boundary.
    progress(Progress {
        stage: Stage::Checking,
        applications: count,
        percent: Some(99),
    })?;
    findings.extend(schema::validate_envelope(&file, &doc, count));
    let references = crate::coverage::reference_dates(&doc.header, &data);
    findings.extend(schema::reference_warnings(&file, &references));

    let mut stopped = false;
    if options.fail_fast {
        let mut structural = schema::validate_batch(&file, &doc);
        stopped = findings
            .iter()
            .chain(&structural)
            .any(|f| f.severity == Severity::Error);
        if stopped {
            for f in &mut structural {
                f.associate(&doc.apps);
            }
            findings.extend(structural);
        } else {
            checks.prepare(&options, &mut progress)?;
        }
    }
    if !stopped {
        checks.process(&file, &doc, &mut findings)?;
    }
    let mut coverage = Coverage::new(
        mode,
        doc.aces_version.take().or(doc.header.aces_version.take()),
        stopped,
    );
    coverage.references = references;
    let collapsed = checks.catalog.collapsed;
    drop(doc);
    drop(checks);
    progress(Progress {
        stage: Stage::Organizing,
        applications: count,
        percent: None,
    })?;

    let suppressed_fit006 = suppress_redundant_fit006(&mut findings);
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
            .then_with(|| a.location.byte_offset.cmp(&b.location.byte_offset))
            .then_with(|| a.rule_id.0.cmp(&b.rule_id.0))
    });
    let summary = build_summary(&findings, suppressed_fit006, collapsed);
    Ok(ValidationResult {
        coverage,
        findings,
        app_count: count,
        summary,
    })
}

#[derive(Default)]
struct BatchChecks {
    catalog: CatalogIndex,
    reference: Vec<Box<dyn Check>>,
    lookup: Option<Arc<fitment_refdb::RefDbLookup>>,
    verified_fields: [bool; crate::model::VEHICLE_FIELD_COUNT],
    pool: Option<rayon::ThreadPool>,
}

impl BatchChecks {
    fn prepare(
        &mut self,
        options: &ValidationOptions,
        progress: &mut impl FnMut(Progress) -> Result<()>,
    ) -> Result<()> {
        let Some(db) = &options.refdb else {
            return Ok(());
        };
        progress(Progress {
            stage: Stage::References,
            applications: 0,
            percent: None,
        })?;
        if let Some(n) = options.threads {
            anyhow::ensure!(
                (1..=256).contains(&n),
                "Choose between 1 and 256 worker threads."
            );
            self.pool = Some(rayon::ThreadPoolBuilder::new().num_threads(n).build()?);
        }
        let lookup = Arc::new(db.load_lookup()?);
        self.lookup = Some(lookup.clone());
        self.reference = vec![
            Box::new(VcdbBaseVehicleCheck {
                lookup: lookup.clone(),
            }),
            Box::new(VcdbAttributesCheck {
                lookup: lookup.clone(),
            }),
            Box::new(PcdbPartTypePositionCheck {
                lookup: lookup.clone(),
            }),
            Box::new(QdbQualifierCheck { lookup }),
        ];
        Ok(())
    }

    fn process(
        &mut self,
        file: &str,
        doc: &crate::AcesDocument,
        findings: &mut Vec<Finding>,
    ) -> Result<()> {
        let start = findings.len();
        findings.extend(schema::validate_batch(file, doc));
        self.catalog.check(file, &doc.apps, findings);
        if let Some(db) = &self.lookup {
            // Check availability once per field, across batches, before any
            // missing mapping can be misreported as an invalid catalog ID.
            for app in &doc.apps {
                for (index, (key, value)) in app.vehicle_fields().into_iter().enumerate() {
                    if value.is_some() && !self.verified_fields[index] {
                        db.require_vehicle_field(key)?;
                        self.verified_fields[index] = true;
                    }
                }
            }
            let run = || {
                self.reference
                    .par_iter()
                    .map(|check| check.run(file, &doc.apps))
                    .collect::<Vec<_>>()
            };
            let batches = match &self.pool {
                Some(pool) => pool.install(run),
                None => run(),
            };
            findings.extend(batches.into_iter().flatten());
        }
        for finding in &mut findings[start..] {
            finding.associate(&doc.apps);
        }
        Ok(())
    }
}
