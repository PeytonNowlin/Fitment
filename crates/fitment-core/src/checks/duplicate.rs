use super::overlap::{run_rule, Constraints};
use crate::check::Check;
use crate::finding::Finding;
use crate::model::App;
use crate::rule::RuleId;

pub(super) fn matches(a: &Constraints, b: &Constraints) -> bool {
    !a.unrecognized && a == b
}

pub struct DuplicateCheck;

impl Check for DuplicateCheck {
    fn name(&self) -> &'static str {
        "duplicate"
    }
    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        run_rule(file, apps, RuleId::FIT002)
    }
}
