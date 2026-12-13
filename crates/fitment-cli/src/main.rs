use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use fitment_app::{
    build_report, diff_files, format_diff, import_refdb, refdb_stats, validate_with_progress,
    ImportPaths, ValidateParams, ACES_VERSION, VERSION,
};
use fitment_core::pipeline::Stage;
use fitment_core::severity::Severity;
use fitment_report::{format_diff_human, OutputFormat};
use std::io::{BufWriter, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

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
        /// Basic skips all reference access. Supplying --refdb alone selects Enhanced.
        #[arg(long, value_parser = ["basic", "enhanced"])]
        mode: Option<String>,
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
        /// Skip catalog and refdb checks when any error-severity finding exists
        #[arg(long)]
        fail_fast: bool,
        /// Print per-rule counts (and suppressed redundant FIT006) after findings
        #[arg(long)]
        summary: bool,
        /// Show stages and application counts on standard error
        #[arg(long)]
        progress: bool,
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
        .with_writer(std::io::stderr)
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Validate {
            file,
            mode,
            refdb,
            format,
            severity,
            suppress,
            threads,
            fail_fast,
            summary,
            progress,
        } => cmd_validate(ValidateCommand {
            params: ValidateParams {
                mode: match mode.as_deref() {
                    Some("basic") => fitment_core::Mode::Basic,
                    Some("enhanced") => fitment_core::Mode::Enhanced,
                    _ if refdb.is_some() => fitment_core::Mode::Enhanced,
                    _ => fitment_core::Mode::Basic,
                },
                file,
                refdb,
                severity,
                suppress,
                threads,
                fail_fast,
            },
            format,
            summary,
            progress,
        }),
        Commands::Diff { old, new, format } => cmd_diff(old, new, format),
        Commands::ImportVcdb { dir, to } => cmd_import(to, Some(dir), None, None),
        Commands::ImportPcdb { dir, to } => cmd_import(to, None, Some(dir), None),
        Commands::ImportQdb { dir, to } => cmd_import(to, None, None, Some(dir)),
        Commands::Info { refdb } => cmd_info(refdb),
    }
}

struct ValidateCommand {
    params: ValidateParams,
    format: String,
    summary: bool,
    progress: bool,
}

fn cmd_validate(cmd: ValidateCommand) -> Result<ExitCode> {
    let output_format = OutputFormat::parse(&cmd.format).with_context(|| {
        format!(
            "unknown format '{}', use human|csv|json|ndjson|sarif",
            cmd.format
        )
    })?;

    let file = cmd.params.file.clone();
    let mut previous = None;
    let result = validate_with_progress(cmd.params, |p| {
        let current = (p.stage, p.percent);
        if !cmd.progress || previous == Some(current) {
            return Ok(());
        }
        previous = Some(current);
        match p.stage {
            Stage::Preparing => eprintln!("Preparing catalog"),
            Stage::References => eprintln!("Loading reference data"),
            Stage::Checking => eprintln!(
                "Checking {} applications ({}%)",
                p.applications,
                p.percent.unwrap_or_default()
            ),
            Stage::Organizing => {
                eprintln!("Organizing findings for {} applications", p.applications)
            }
        }
        Ok(())
    })?;

    let report = build_report(&file, result, cmd.summary);
    let has_errors = report
        .findings
        .iter()
        .any(|f| f.severity == Severity::Error);

    if output_format == OutputFormat::Ndjson && report.findings.is_empty() {
        eprintln!(
            "{} · {}",
            report.coverage.mode.label(),
            report.coverage.description()
        );
    }
    let stdout = std::io::stdout();
    let color = stdout.is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let mut writer = BufWriter::new(stdout.lock());
    if color && output_format == OutputFormat::Human {
        fitment_report::write_human(&report, &mut writer, true)?;
    } else {
        fitment_report::write_validation(output_format, &report, &mut writer)?;
    }
    writer.flush()?;

    if has_errors {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn cmd_diff(old: PathBuf, new: PathBuf, format: String) -> Result<ExitCode> {
    let diff = diff_files(old, new)?;
    let out = match format.to_lowercase().as_str() {
        "human" => format_diff_human(&diff),
        "json" => format_diff(&diff)?,
        other => bail!("unknown diff format '{other}', use human|json"),
    };
    print!("{out}");
    Ok(ExitCode::SUCCESS)
}

fn cmd_import(
    to: PathBuf,
    vcdb_dir: Option<PathBuf>,
    pcdb_dir: Option<PathBuf>,
    qdb_dir: Option<PathBuf>,
) -> Result<ExitCode> {
    import_refdb(ImportPaths {
        refdb: to.clone(),
        vcdb_dir,
        pcdb_dir,
        qdb_dir,
    })?;
    eprintln!("imported into {}", to.display());
    Ok(ExitCode::SUCCESS)
}

fn cmd_info(refdb: Option<PathBuf>) -> Result<ExitCode> {
    println!("fitment {VERSION}");
    println!("aces schema: {ACES_VERSION}");
    if let Some(path) = refdb {
        let stats = refdb_stats(&path)?;
        for (k, v) in stats.meta {
            println!("refdb {k}: {v}");
        }
    }
    Ok(ExitCode::SUCCESS)
}
