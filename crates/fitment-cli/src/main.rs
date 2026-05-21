use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use fitment_core::diff::diff_apps;
use fitment_core::parser;
use fitment_core::pipeline::{run_validation, ValidationOptions};
use fitment_core::severity::Severity;
use fitment_core::suppress;
use fitment_refdb::{import_pcdb, import_qdb, import_vcdb, RefDb};
use fitment_report::{
    format_diff_human, format_diff_json, format_validation, OutputFormat, ValidationReport,
};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ACES_VERSION: &str = "4.2";

#[derive(Parser)]
#[command(name = "fitment", version = VERSION, about = "ACES 4.2 validator")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Validate an ACES XML file
    Validate {
        file: PathBuf,
        #[arg(long)]
        refdb: Option<PathBuf>,
        #[arg(long, default_value = "human")]
        format: String,
        #[arg(long, default_value = "warning")]
        severity: String,
        #[arg(long)]
        suppress: Option<PathBuf>,
        #[arg(long)]
        threads: Option<usize>,
        /// Print per-rule counts (and suppressed redundant FIT006) after findings
        #[arg(long)]
        summary: bool,
    },
    /// Net-change diff between two ACES files
    Diff {
        old: PathBuf,
        new: PathBuf,
        #[arg(long, default_value = "human")]
        format: String,
    },
    /// Import VCdb ASCII drop into a reference database
    ImportVcdb {
        dir: PathBuf,
        #[arg(long)]
        to: PathBuf,
    },
    /// Import PCdb ASCII drop into a reference database
    ImportPcdb {
        dir: PathBuf,
        #[arg(long)]
        to: PathBuf,
    },
    /// Import Qdb ASCII drop into a reference database
    ImportQdb {
        dir: PathBuf,
        #[arg(long)]
        to: PathBuf,
    },
    /// Print tool and reference database metadata
    Info {
        #[arg(long)]
        refdb: Option<PathBuf>,
    },
}

fn main() -> Result<ExitCode> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Validate {
            file,
            refdb,
            format,
            severity,
            suppress,
            threads,
            summary,
        } => cmd_validate(file, refdb, format, severity, suppress, threads, summary),
        Commands::Diff { old, new, format } => cmd_diff(old, new, format),
        Commands::ImportVcdb { dir, to } => cmd_import_vcdb(dir, to),
        Commands::ImportPcdb { dir, to } => cmd_import_pcdb(dir, to),
        Commands::ImportQdb { dir, to } => cmd_import_qdb(dir, to),
        Commands::Info { refdb } => cmd_info(refdb),
    }
}

fn cmd_validate(
    file: PathBuf,
    refdb: Option<PathBuf>,
    format: String,
    severity: String,
    suppress: Option<PathBuf>,
    threads: Option<usize>,
    summary: bool,
) -> Result<ExitCode> {
    let output_format = OutputFormat::parse(&format)
        .with_context(|| format!("unknown format '{format}', use human|json|ndjson|sarif"))?;

    let threshold = parse_severity(&severity)?;

    let suppressions = if let Some(path) = suppress {
        suppress::load_suppressions(path)?
    } else {
        Vec::new()
    };

    let refdb_handle = if let Some(path) = refdb {
        Some(Arc::new(RefDb::open(path)?))
    } else {
        None
    };

    let result = run_validation(
        &file,
        ValidationOptions {
            severity_threshold: threshold,
            suppressions,
            refdb: refdb_handle,
            threads,
        },
    )?;

    let report = ValidationReport {
        tool: "Fitment".to_string(),
        version: VERSION.to_string(),
        aces_version: ACES_VERSION.to_string(),
        file: file.display().to_string(),
        app_count: result.app_count,
        finding_count: result.findings.len(),
        findings: result.findings,
        summary: if summary { Some(result.summary) } else { None },
    };

    let has_errors = report
        .findings
        .iter()
        .any(|f| f.severity == Severity::Error);

    print!("{}", format_validation(output_format, &report)?);

    if has_errors {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn cmd_diff(old: PathBuf, new: PathBuf, format: String) -> Result<ExitCode> {
    let old_doc = parser::parse_file(&old)?;
    let new_doc = parser::parse_file(&new)?;
    let diff = diff_apps(&old_doc.apps, &new_doc.apps);

    let out = match format.to_lowercase().as_str() {
        "human" => format_diff_human(&diff),
        "json" => format_diff_json(&diff)?,
        other => bail!("unknown diff format '{other}', use human|json"),
    };
    print!("{out}");
    Ok(ExitCode::SUCCESS)
}

fn cmd_import_vcdb(dir: PathBuf, to: PathBuf) -> Result<ExitCode> {
    let db = RefDb::open(&to)?;
    import_vcdb(&db, dir)?;
    eprintln!("VCdb imported into {}", to.display());
    Ok(ExitCode::SUCCESS)
}

fn cmd_import_pcdb(dir: PathBuf, to: PathBuf) -> Result<ExitCode> {
    let db = RefDb::open(&to)?;
    import_pcdb(&db, dir)?;
    eprintln!("PCdb imported into {}", to.display());
    Ok(ExitCode::SUCCESS)
}

fn cmd_import_qdb(dir: PathBuf, to: PathBuf) -> Result<ExitCode> {
    let db = RefDb::open(&to)?;
    import_qdb(&db, dir)?;
    eprintln!("Qdb imported into {}", to.display());
    Ok(ExitCode::SUCCESS)
}

fn cmd_info(refdb: Option<PathBuf>) -> Result<ExitCode> {
    println!("fitment {VERSION}");
    println!("aces schema: {ACES_VERSION}");
    if let Some(path) = refdb {
        let db = RefDb::open(path)?;
        for (k, v) in db.meta()? {
            println!("refdb {k}: {v}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_severity(s: &str) -> Result<Severity> {
    match s.to_lowercase().as_str() {
        "error" => Ok(Severity::Error),
        "warning" => Ok(Severity::Warning),
        "info" => Ok(Severity::Info),
        "all" => Ok(Severity::Info),
        other => bail!("unknown severity '{other}', use error|warning|info|all"),
    }
}
