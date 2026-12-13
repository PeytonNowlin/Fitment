use crate::files::{require_type, write_atomically};
use crate::state::{AppSettings, Run};
use anyhow::{ensure, Context, Result};
use fitment_app::{build_report, review::Review, validate_with_progress, ValidateParams};
use fitment_core::{coverage::ReferenceDate, pipeline::Progress, Mode};
use fitment_report::{format_validation, OutputFormat};
use serde::Deserialize;
use std::fs::{self, File, Metadata};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{atomic::Ordering, Arc};
use std::time::SystemTime;

#[derive(Debug, Deserialize)]
pub struct ValidateRequest {
    pub id: String,
    pub file: PathBuf,
    pub mode: Mode,
    pub sample: Option<String>,
    pub compare: bool,
    #[serde(default)]
    pub dates: Option<Vec<ReferenceDate>>,
}

pub struct Stored {
    pub id: String,
    pub review: Review,
    source: Source,
}

enum Source {
    Sample(&'static [u8]),
    Catalog(PathBuf, Stamp),
}

#[derive(PartialEq, Eq)]
struct Stamp {
    length: u64,
    modified: SystemTime,
    #[cfg(unix)]
    inode: u64,
}

impl Stamp {
    fn new(meta: Metadata) -> Result<Self> {
        ensure!(meta.is_file(), "Choose an XML file.");
        Ok(Self {
            length: meta.len(),
            modified: meta.modified()?,
            #[cfg(unix)]
            inode: std::os::unix::fs::MetadataExt::ino(&meta),
        })
    }
}

impl Source {
    fn confirm(&self, file: &File) -> Result<()> {
        if let Self::Catalog(_, stamp) = self {
            ensure!(
                Stamp::new(file.metadata()?)? == *stamp,
                "The catalog has changed. Check it again to see the current XML."
            );
        }
        Ok(())
    }
}

impl Stored {
    // Read from a known report position on demand. The webview cannot pass
    // arbitrary file paths or offsets to this command.
    pub fn snippet(&self, index: usize, related: bool) -> Result<String> {
        const MAX: usize = 4096;
        let finding = self
            .review
            .report
            .findings
            .get(index)
            .context("Select an issue.")?;
        let offset = if related {
            finding
                .details
                .as_ref()
                .and_then(|d| d.get("related_byte_offset")?.as_u64())
        } else {
            finding.location.byte_offset
        }
        .context("This issue does not have an XML location.")?;
        let mut bytes = Vec::with_capacity(MAX);
        match &self.source {
            Source::Sample(data) => {
                let start = usize::try_from(offset)?;
                bytes.extend_from_slice(
                    data.get(start..)
                        .context("Invalid location.")?
                        .split_at((data.len() - start).min(MAX))
                        .0,
                );
            }
            Source::Catalog(path, _) => {
                let mut file = File::open(path)
                    .context("The original file is unavailable. Check the catalog again.")?;
                self.source.confirm(&file)?;
                file.seek(SeekFrom::Start(offset))?;
                (&mut file).take(MAX as u64).read_to_end(&mut bytes)?;
                self.source.confirm(&file)?;
            }
        }
        let xml = String::from_utf8_lossy(&bytes);
        let end =
            if xml.starts_with("<App ") || xml.starts_with("<App\n") || xml.starts_with("<App>") {
                if let Some(close) = xml.find('>').filter(|&close| xml[..close].ends_with('/')) {
                    Some(close + 1)
                } else {
                    xml.find("</App>").map(|n| n + 6)
                }
            } else {
                xml.find('\n').or_else(|| xml.find('>').map(|n| n + 1))
            };
        Ok(match end {
            Some(n) => xml[..n].trim().to_string(),
            None if bytes.len() == MAX => format!("{}…", xml.trim()),
            None => xml.trim().to_string(),
        })
    }
}

fn sample_data(sample: &str) -> Result<(&'static str, &'static [u8])> {
    match sample {
        "original" => Ok((
            "brake-pads.xml",
            include_bytes!("../../../../fixtures/examples/brake-pads.xml"),
        )),
        "corrected" => Ok((
            "brake-pads-corrected.xml",
            include_bytes!("../../../../fixtures/examples/brake-pads-corrected.xml"),
        )),
        _ => anyhow::bail!("Choose a built-in sample."),
    }
}

pub fn execute(
    req: ValidateRequest,
    settings: AppSettings,
    run: &Run,
    mut notify: impl FnMut(Progress),
) -> Result<Stored> {
    let check_cancelled = || {
        ensure!(!run.cancelled.load(Ordering::Relaxed), "Check cancelled.");
        Ok::<_, anyhow::Error>(())
    };
    check_cancelled()?;
    let temp;
    let (source, file, public_file) = if let Some(sample) = &req.sample {
        ensure!(req.mode == Mode::Basic, "The synthetic sample uses Basic.");
        let (name, bytes) = sample_data(sample)?;
        temp = tempfile::tempdir()?;
        let path = temp.path().join(name);
        fs::write(&path, bytes)?;
        (Source::Sample(bytes), path, PathBuf::from(name))
    } else {
        require_type(&req.file, &["xml"])?;
        let meta = fs::metadata(&req.file)
            .context("Cannot find this catalog. Choose an accessible XML file.")?;
        let source = Source::Catalog(req.file.clone(), Stamp::new(meta)?);
        (source, req.file.clone(), req.file)
    };
    let mut sent = None;
    let options = ValidateParams {
        file: file.clone(),
        mode: req.mode,
        refdb: settings.references(),
        // Presentation filters must never change totals, exports or comparisons.
        severity: "all".into(),
        suppress: if req.sample.is_some() {
            None
        } else {
            settings
                .suppress_path
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        },
        threads: settings.threads,
        fail_fast: false,
    };
    let result = validate_with_progress(options, |p| {
        check_cancelled()?;
        let key = (p.stage, p.percent);
        if sent != Some(key) {
            notify(p);
            sent = Some(key);
        }
        Ok(())
    })?;
    check_cancelled()?;
    if let Some(dates) = req.dates.filter(|_| req.mode == Mode::Enhanced) {
        ensure!(
            dates == result.coverage.references,
            "Reference dates changed. Review the releases again before continuing."
        );
    }
    if req.sample.is_none() {
        source.confirm(&File::open(&file)?)?;
    }
    let mut report = build_report(&public_file, result, true);
    if req.sample.is_some() {
        for finding in &mut report.findings {
            finding.location.file.clone_from(&report.file);
        }
    }
    let review = Review::new(Arc::new(report), run.previous.clone());
    check_cancelled()?;
    Ok(Stored {
        id: req.id,
        review,
        source,
    })
}

pub fn export(saved: &Stored, format: &str, path: &Path) -> Result<()> {
    let format = OutputFormat::parse(format).context("Select a report format.")?;
    require_type(
        path,
        match format {
            OutputFormat::Csv => &["csv"],
            OutputFormat::Json => &["json"],
            OutputFormat::Sarif => &["sarif"],
            OutputFormat::Ndjson => &["ndjson"],
            OutputFormat::Human => &["txt"],
        },
    )?;
    let report = &saved.review.report;
    write_atomically(path, |w| {
        match format {
            OutputFormat::Csv => fitment_report::write_csv(report, w)?,
            OutputFormat::Json => serde_json::to_writer_pretty(w, report)?,
            _ => w.write_all(format_validation(format, report)?.as_bytes())?,
        }
        Ok(())
    })
}
