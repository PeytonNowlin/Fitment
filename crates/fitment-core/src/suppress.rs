use crate::finding::Finding;
use crate::rule::RuleId;
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

/// `.fitment-ignore` entry: `FIT002` or `FIT002:app_id=123`
#[derive(Debug, Clone)]
pub struct Suppression {
    pub rule_id: RuleId,
    pub app_id: Option<String>,
}

pub fn load_suppressions(path: impl AsRef<Path>) -> Result<Vec<Suppression>> {
    let content = fs::read_to_string(path.as_ref())
        .with_context(|| format!("reading suppressions {}", path.as_ref().display()))?;
    parse_suppressions(&content)
}

pub fn parse_suppressions(content: &str) -> Result<Vec<Suppression>> {
    let mut output = Vec::new();
    for (index, raw) in content.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let invalid = || {
            anyhow::anyhow!(
                "Invalid exclusion on line {}. Use FIT001 through FIT008, optionally followed by :app_id=17.",
                index + 1
            )
        };
        let (rule, app_id) = if let Some((rule, scope)) = line.split_once(':') {
            let id = scope
                .trim()
                .strip_prefix("app_id=")
                .map(str::trim)
                .filter(|v| !v.is_empty() && !v.contains([':', '=']))
                .ok_or_else(invalid)?;
            (rule.trim(), Some(id.to_owned()))
        } else {
            (line, None)
        };
        let rule_id = RuleId::from(rule);
        if rule_id.name() == "unknown" {
            return Err(invalid());
        }
        output.push(Suppression { rule_id, app_id });
    }
    Ok(output)
}

pub fn apply_suppressions(findings: Vec<Finding>, suppressions: &[Suppression]) -> Vec<Finding> {
    if suppressions.is_empty() {
        return findings;
    }
    findings
        .into_iter()
        .filter(|f| !is_suppressed(f, suppressions))
        .collect()
}

fn is_suppressed(finding: &Finding, suppressions: &[Suppression]) -> bool {
    suppressions.iter().any(|s| {
        if s.rule_id != finding.rule_id {
            return false;
        }
        match (&s.app_id, &finding.location.app_id) {
            (None, _) => true,
            (Some(want), Some(got)) => want == got,
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_suppressions() {
        let s = parse_suppressions("# comment\nFIT002\nFIT003:app_id=42\n").unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].rule_id, RuleId::from("FIT002"));
        assert_eq!(s[1].app_id.as_deref(), Some("42"));
    }
}
