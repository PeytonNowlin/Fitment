use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// DuckDB `read_csv` options for AutoCare pipe-delimited ASCII (may contain `<tags>` in text).
pub const READ_CSV_OPTS: &str =
    "delim = '|', header = true, strict_mode = false, ignore_errors = true";

/// Find a file in `dir` whose name equals `name` or ends with `_{name}` (AutoCare dated drops).
pub fn find_table_file(dir: &Path, name: &str) -> Result<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Ok(exact);
    }

    let suffix = format!("_{name}");
    let mut matches = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if fname == name || fname.ends_with(&suffix) {
            matches.push(path);
        }
    }

    match matches.len() {
        0 => bail!(
            "no file named {name} or *{suffix} in {}",
            dir.display()
        ),
        1 => Ok(matches.remove(0)),
        _ => {
            matches.sort();
            Ok(matches.remove(0))
        }
    }
}

/// Build a normalized column name → index map from a pipe-delimited header line.
#[allow(dead_code)]
pub fn column_map(header_line: &str) -> HashMap<String, usize> {
    header_line
        .split('|')
        .enumerate()
        .map(|(i, col)| (normalize_col(col), i))
        .collect()
}

#[allow(dead_code)]
pub fn normalize_col(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[allow(dead_code)]
pub fn col_idx(map: &HashMap<String, usize>, names: &[&str]) -> Option<usize> {
    names.iter().find_map(|n| map.get(&normalize_col(n)).copied())
}

#[allow(dead_code)]
pub fn read_header(path: &Path) -> Result<HashMap<String, usize>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    let header = content
        .lines()
        .next()
        .context("empty file, expected header row")?;
    Ok(column_map(header))
}
