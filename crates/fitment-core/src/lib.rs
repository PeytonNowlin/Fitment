//! Fitment core: ACES 4.2 parsing, validation, and diffing.

pub mod check;
pub mod checks;
pub mod coverage;
pub use coverage::{Coverage, Mode};
pub mod diff;
pub mod finding;
pub mod model;
pub mod parser;
pub mod pipeline;
pub mod rule;
pub mod schema;
pub mod severity;
pub mod summary;
pub mod suppress;

pub use check::Check;
pub use diff::{diff_apps, DiffChange, DiffResult};
pub use finding::{Finding, Location};
pub use model::{AcesDocument, App, Header};
pub use pipeline::{run_validation, ValidationOptions, ValidationResult};
pub use rule::RuleId;
pub use severity::Severity;
pub use summary::{build_summary, suppress_redundant_fit006, ValidationSummary};
