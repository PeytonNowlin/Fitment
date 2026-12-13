use super::overlap::{run_rule, Constraints};
use crate::check::Check;
use crate::finding::Finding;
use crate::model::App;
use crate::rule::RuleId;

pub(super) fn matches(a: &Constraints, b: &Constraints) -> bool {
    a.same_scope(b) && (a.notes != b.notes || a.quantity != b.quantity)
}

pub struct CncOverlapCheck;

impl Check for CncOverlapCheck {
    fn name(&self) -> &'static str {
        "cnc_overlap"
    }
    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        run_rule(file, apps, RuleId::FIT004)
    }
}
