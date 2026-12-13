use crate::rule::RuleId;
use crate::severity::Severity;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Location {
    pub file: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub app_id: Option<String>,
    pub byte_offset: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub rule_id: RuleId,
    pub severity: Severity,
    pub message: String,
    pub location: Location,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl Finding {
    pub fn new(
        rule_id: RuleId,
        severity: Severity,
        message: impl Into<String>,
        location: Location,
    ) -> Self {
        Self {
            rule_id,
            severity,
            message: message.into(),
            location,
            details: None,
        }
    }

    pub fn part(&self) -> Option<&str> {
        self.details.as_ref()?.get("part")?.as_str()
    }

    pub fn related_app(&self) -> Option<&str> {
        let details = self.details.as_ref()?;
        details
            .get("related_app_id")
            .or_else(|| details.get("duplicate_of"))?
            .as_str()
    }

    pub(crate) fn associate(&mut self, apps: &[crate::model::App]) {
        let Some(offset) = self.location.byte_offset else {
            return;
        };
        let Ok(index) = apps.binary_search_by_key(&offset, |a| a.location.byte_offset) else {
            return;
        };
        let app = &apps[index];
        if let Some(part) = &app.part {
            self.details.get_or_insert_with(|| serde_json::json!({}))["part"] =
                part.as_str().into();
        }
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }
}
