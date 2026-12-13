use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

pub const READ_CSV_OPTS: &str =
    "delim = '|', header = true, strict_mode = true, all_varchar = true";

pub(crate) fn matches_table(filename: &str, table: &str) -> bool {
    filename.eq_ignore_ascii_case(table)
        || filename
            .rsplit_once('_')
            .is_some_and(|(_, name)| name.eq_ignore_ascii_case(table))
}

pub fn find_table_file(dir: &Path, name: &str) -> Result<PathBuf> {
    optional_table_file(dir, name)?.with_context(|| format!("Missing {name} in {}", dir.display()))
}

pub fn optional_table_file(dir: &Path, name: &str) -> Result<Option<PathBuf>> {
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
        if matches_table(fname, name) {
            matches.push(path);
        }
    }

    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => bail!(
            "Multiple copies of {name} in {}. Choose one release.",
            dir.display()
        ),
    }
}
