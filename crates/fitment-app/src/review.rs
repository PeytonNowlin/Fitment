//! A review keeps at most two reports. Only a page of the selected issue group
//! crosses the desktop IPC boundary, even when a file has thousands of problems.
use fitment_core::{Coverage, Finding, Mode, Severity};
use fitment_report::{advice, copy_issue, reference_detail, Advice, ValidationReport};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

const PAGE_SIZE: usize = 25;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub view: String,
    pub severity: Option<String>,
    pub search: String,
    pub group: Option<String>,
    pub offset: usize,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub file: String,
    pub app_count: usize,
    pub errors: usize,
    pub warnings: usize,
    pub info: usize,
    pub coverage: Coverage,
    pub comparison: Option<Comparison>,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub file: String,
    pub resolved: usize,
    pub remaining: usize,
    pub new: usize,
    pub reliable: bool,
    pub caution: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub matched: usize,
    pub groups: Vec<Group>,
    pub selected: Option<String>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub items: Vec<Issue>,
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub title: &'static str,
    pub severity: Severity,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct Issue {
    pub index: usize,
    pub status: &'static str,
    pub rule_id: String,
    pub severity: Severity,
    pub guide: Advice,
    pub part: Option<String>,
    pub app_id: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub related_app: Option<String>,
    pub related_line: Option<u64>,
    pub message: String,
    pub detail: String,
    pub share: String,
}

pub struct Review {
    pub report: Arc<ValidationReport>,
    previous: Option<Arc<ValidationReport>>,
    remaining: Vec<bool>,
    resolved: Vec<bool>,
}

// IDs and issue causes survive file renames and line shifts. Include the
// diagnostic so that two different missing qualifiers don't cancel each other.
#[derive(PartialEq, Eq, Hash)]
struct Identity<'a> {
    rule: &'a str,
    app: Option<&'a str>,
    part: Option<&'a str>,
    related: Option<&'a str>,
    cause: &'a str,
}

fn identity(f: &Finding) -> Identity<'_> {
    Identity {
        rule: &f.rule_id.0,
        app: f.location.app_id.as_deref(),
        part: f.part(),
        related: f.related_app(),
        cause: &f.message,
    }
}

fn file_name(report: &ValidationReport) -> String {
    Path::new(&report.file)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn caution(before: &Coverage, after: &Coverage) -> Option<&'static str> {
    if before.mode != after.mode
        || before.checked != after.checked
        || before.skipped != after.skipped
        || before.rules_version != after.rules_version
        || before.input_version != after.input_version
        || before.stopped_early
        || after.stopped_early
    {
        Some("Check coverage or ACES versions differ. Use the same mode and versions to confirm corrections.")
    } else if before.references != after.references
        || (after.mode == Mode::Enhanced
            && (after.references.len() != 3
                || after.references.iter().any(|d| d.status != "match")))
    {
        Some("Reference dates changed, differ or are unknown. Verify the releases before relying on this comparison.")
    } else if before.suppressed + after.suppressed + before.filtered + after.filtered > 0 {
        Some("Some issues were hidden. Check both files without exclusions to confirm every correction.")
    } else {
        None
    }
}

impl Review {
    pub fn new(report: Arc<ValidationReport>, previous: Option<Arc<ValidationReport>>) -> Self {
        let mut remaining = Vec::new();
        let mut resolved = Vec::new();
        if let Some(prior) = &previous {
            let mut unmatched: HashMap<_, Vec<usize>> = HashMap::new();
            for (index, finding) in prior.findings.iter().enumerate().rev() {
                unmatched.entry(identity(finding)).or_default().push(index);
            }
            resolved.resize(prior.findings.len(), true);
            for finding in &report.findings {
                let found = unmatched.get_mut(&identity(finding)).and_then(Vec::pop);
                if let Some(index) = found {
                    resolved[index] = false;
                }
                remaining.push(found.is_some());
            }
        }
        Self {
            report,
            previous,
            remaining,
            resolved,
        }
    }

    pub fn summary(&self) -> Summary {
        let mut summary = Summary {
            file: file_name(&self.report),
            app_count: self.report.app_count,
            errors: 0,
            warnings: 0,
            info: 0,
            coverage: self.report.coverage.clone(),
            comparison: self.previous.as_ref().map(|prior| {
                let remaining = self.remaining.iter().filter(|&&v| v).count();
                let caution = caution(&prior.coverage, &self.report.coverage);
                Comparison {
                    file: file_name(prior),
                    remaining,
                    resolved: prior.findings.len() - remaining,
                    new: self.report.findings.len() - remaining,
                    reliable: caution.is_none(),
                    caution,
                }
            }),
        };
        for f in &self.report.findings {
            match f.severity {
                Severity::Error => summary.errors += 1,
                Severity::Warning => summary.warnings += 1,
                Severity::Info => summary.info += 1,
            }
        }
        summary
    }

    fn status(&self, index: usize, prior: bool) -> &'static str {
        if prior {
            "resolved"
        } else if self.previous.is_none() {
            "current"
        } else if self.remaining[index] {
            "remaining"
        } else {
            "new"
        }
    }

    pub fn page(&self, query: &Query) -> Page {
        let prior = query.view == "resolved";
        let report = if prior {
            self.previous.as_ref()
        } else {
            Some(&self.report)
        };
        let search = query.search.trim().to_lowercase();
        let mut counts: BTreeMap<_, Group> = BTreeMap::new();
        let mut matched = Vec::new();
        if let Some(report) = report {
            for (i, f) in report.findings.iter().enumerate() {
                if prior && !self.resolved[i] {
                    continue;
                }
                let status = self.status(i, prior);
                if !matches!(query.view.as_str(), "" | "current") && query.view != status {
                    continue;
                }
                if let Some(level) = &query.severity {
                    if level != "all" && level != &f.severity.to_string() {
                        continue;
                    }
                }
                let title = advice(f).title;
                if !search.is_empty()
                    && ![
                        Some(title),
                        f.part(),
                        f.location.app_id.as_deref(),
                        f.related_app(),
                        Some(&f.rule_id.0),
                        Some(&f.message),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|s| s.to_lowercase().contains(&search))
                {
                    continue;
                }
                let group = counts.entry(title).or_insert(Group {
                    title,
                    severity: f.severity,
                    count: 0,
                });
                group.severity = group.severity.max(f.severity);
                group.count += 1;
                matched.push((title, i));
            }
        }
        let mut groups: Vec<_> = counts.into_values().collect();
        groups.sort_by_key(|g| (Reverse(g.severity), Reverse(g.count), g.title));
        let selected = groups
            .iter()
            .find(|g| Some(g.title) == query.group.as_deref())
            .or_else(|| groups.first())
            .map(|g| g.title.to_owned());
        let mut page = Page {
            matched: matched.len(),
            offset: query.offset,
            limit: PAGE_SIZE,
            selected,
            groups,
            total: 0,
            items: Vec::new(),
        };
        let Some(report) = report else { return page };
        for (title, index) in matched {
            if Some(title) != page.selected.as_deref() {
                continue;
            }
            page.total += 1;
            if page.total <= query.offset || page.items.len() == PAGE_SIZE {
                continue;
            }
            let f = &report.findings[index];
            page.items.push(Issue {
                index,
                status: self.status(index, prior),
                severity: f.severity,
                rule_id: f.rule_id.0.clone(),
                guide: advice(f),
                part: f.part().map(str::to_owned),
                app_id: f.location.app_id.clone(),
                line: f.location.line,
                column: f.location.column,
                related_app: f.related_app().map(str::to_owned),
                related_line: f
                    .details
                    .as_ref()
                    .and_then(|d| d.get("related_line")?.as_u64()),
                message: f.message.clone(),
                detail: reference_detail(f),
                share: copy_issue(f, &report.coverage),
            });
        }
        page
    }
}
