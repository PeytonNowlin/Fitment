use crate::finding::Finding;
use crate::model::App;

/// Validation check over a batch of parsed applications.
pub trait Check: Send + Sync {
    fn name(&self) -> &'static str;
    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding>;
}
