use anyhow::{ensure, Context, Result};
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn require_type(path: &Path, extensions: &[&str]) -> Result<()> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    ensure!(
        extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)),
        "Choose a file ending in .{}.",
        extensions.join(" or .")
    );
    Ok(())
}

pub fn write_atomically(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    let folder = path.parent().context("Choose a folder for this file.")?;
    let mut pending = tempfile::NamedTempFile::new_in(folder)
        .context("Cannot write here. Choose a writable folder.")?;
    {
        let mut writer = BufWriter::new(pending.as_file_mut());
        write(&mut writer)?;
        writer.flush()?;
    }
    pending.as_file().sync_all()?;
    pending
        .persist(path)
        .context("Could not save the file. Check the destination and try again.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_failed_write_preserves_existing_content() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("export.csv");
        std::fs::write(&target, "keep").unwrap();
        let err = write_atomically(&target, |w| {
            w.write_all(b"partial")?;
            anyhow::bail!("out of disk space")
        });
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(target).unwrap(), "keep");
    }
}
