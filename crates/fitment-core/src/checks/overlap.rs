//! Keep one index for FIT002–004. A part can fit several distinct vehicles
//! within a base vehicle. Only intersecting constraints are worth reviewing.
use super::{cnc_overlap, duplicate};
use crate::check::Check;
use crate::finding::{Finding, Location};
use crate::model::{App, AppLocation, NoteRef, QualifierRef};
use crate::rule::RuleId;
use crate::severity::Severity;
use hashbrown::{hash_table::Entry, HashTable};
use std::collections::{hash_map::RandomState, HashMap, HashSet};
use std::hash::BuildHasher;
use std::rc::Rc;

// Most catalogs reuse a few brands and actions across thousands of parts.
// Intern the pair once and keep equality exact, including absent fields.
#[derive(Hash, Eq, PartialEq)]
struct Identity {
    brand: Option<Box<str>>,
    action: Option<Box<str>>,
}

#[derive(Hash, Eq, PartialEq)]
struct Group {
    part: Box<str>,
    base: u32,
    part_type: u32,
    identity: usize,
}

impl Group {
    fn of(app: &App, identities: &mut HashMap<Identity, usize>) -> Option<Self> {
        let part = app.part.as_deref()?.into();
        let base = app.base_vehicle_id?;
        let part_type = app.part_type_id?;
        let key = Identity {
            brand: app
                .brand_aaia_id
                .as_deref()
                .or(app.brand_label.as_deref())
                .map(Into::into),
            action: app.action.as_deref().map(Into::into),
        };
        let next = identities.len();
        let identity = *identities.entry(key).or_insert(next);
        Some(Self {
            part,
            base,
            part_type,
            identity,
        })
    }
}

#[derive(Hash, Eq, PartialEq)]
pub(super) struct Constraints {
    // Most applications constrain only a few of the 26 supported vehicle attributes.
    attributes: Box<[(u8, u32)]>,
    position: Option<u32>,
    pub qualifiers: Box<[QualifierRef]>,
    pub notes: Box<[NoteRef]>,
    pub quantity: Option<Box<str>>,
    pub unrecognized: bool,
}

impl From<&App> for Constraints {
    fn from(app: &App) -> Self {
        let attributes = app
            .vehicle_fields()
            .into_iter()
            .enumerate()
            .filter_map(|(index, (_, id))| id.map(|id| (index as u8, id)))
            .collect();
        let mut qualifiers = app.qualifiers.clone().into_boxed_slice();
        let mut notes = app.notes.clone().into_boxed_slice();
        qualifiers.sort();
        notes.sort();
        Self {
            attributes,
            position: app.position_id,
            qualifiers,
            notes,
            quantity: app.quantity.as_deref().map(Into::into),
            unrecognized: app.unrecognized,
        }
    }
}

impl Constraints {
    pub fn same_scope(&self, other: &Self) -> bool {
        self.attributes == other.attributes
            && self.position == other.position
            && self.qualifiers == other.qualifiers
            && !self.unrecognized
            && !other.unrecognized
    }

    fn intersects(&self, other: &Self) -> bool {
        if matches!((self.position,other.position), (Some(a),Some(b)) if a != b) {
            return false;
        }
        !self.attributes.iter().any(|(index, value)| {
            other
                .attributes
                .iter()
                .any(|(key, id)| key == index && value != id)
        })
    }
}

struct Record {
    id: Box<str>,
    location: AppLocation,
    constraints: Rc<Constraints>,
}

impl Record {
    fn new(app: &App, constraints: Constraints, pool: &mut HashSet<Rc<Constraints>>) -> Self {
        // Avoid a second unbounded index for catalogs with lots of unique notes.
        // Sharing is optional. A cache miss never changes which record matches.
        let shared = pool.get(&constraints).cloned().unwrap_or_else(|| {
            let value = Rc::new(constraints);
            if pool.len() < 4096 {
                pool.insert(Rc::clone(&value));
            }
            value
        });
        Self {
            id: app.app_id.as_str().into(),
            location: app.location.clone(),
            constraints: shared,
        }
    }
}

// The common case is a single application. Inline the first observation and
// allocate space for more only when the same part has a distinct variant.
struct Variants {
    key: Group,
    first: Record,
    others: Vec<Record>,
}

impl Variants {
    fn iter(&self) -> impl Iterator<Item = &Record> {
        std::iter::once(&self.first).chain(&self.others)
    }
}

#[derive(Default)]
pub(crate) struct CatalogIndex {
    // Keep the table small while it grows. The records live together in file order.
    groups: HashTable<usize>,
    records: Vec<Variants>,
    hash: RandomState,
    identities: HashMap<Identity, usize>,
    pool: HashSet<Rc<Constraints>>,
    pub collapsed: usize,
}

impl CatalogIndex {
    pub fn check(&mut self, file: &str, apps: &[App], findings: &mut Vec<Finding>) {
        for app in apps {
            let Some(key) = Group::of(app, &mut self.identities) else {
                continue;
            };
            let current = Constraints::from(app);
            let entry = self.groups.entry(
                self.hash.hash_one(&key),
                |&i| self.records[i].key == key,
                |&i| self.hash.hash_one(&self.records[i].key),
            );
            let group = match entry {
                Entry::Vacant(entry) => {
                    entry.insert(self.records.len());
                    self.records.push(Variants {
                        key,
                        first: Record::new(app, current, &mut self.pool),
                        others: Vec::new(),
                    });
                    continue;
                }
                Entry::Occupied(entry) => &mut self.records[*entry.get()],
            };
            let mut exact = None;
            let mut conflict = None;
            let mut possible = None;
            for record in group.iter() {
                if duplicate::matches(&record.constraints, &current) {
                    exact = Some(record);
                    break;
                }
                if cnc_overlap::matches(&record.constraints, &current) {
                    conflict.get_or_insert(record);
                } else if record.constraints.intersects(&current) {
                    possible.get_or_insert(record);
                }
            }
            let issue = if let Some(other) = exact {
                Some((
                    other,
                    RuleId::duplicate_app(),
                    format!("Duplicate application matches app id '{}'", other.id),
                    vec![RuleId::FIT003, RuleId::FIT004],
                ))
            } else if let Some(other) = conflict {
                let reason = if other.constraints.quantity != current.quantity
                    && other.constraints.notes == current.notes
                {
                    "Different quantities for the same fitment"
                } else {
                    "Review different notes for the same fitment"
                };
                Some((
                    other,
                    RuleId::cnc_overlap(),
                    format!("{reason} as application {}", other.id),
                    vec![RuleId::FIT003],
                ))
            } else {
                possible.map(|other| {
                    let message = format!(
                        "Possible overlap with application {}. Check the vehicle options and qualifiers.",
                        other.id
                    );
                    (other, RuleId::overlap(), message, Vec::new())
                })
            };

            if let Some((other, rule, message, also)) = issue {
                self.collapsed += also.len();
                let mut details = serde_json::json!({
                    "related_app_id": other.id,
                    "related_line": other.location.line,
                    "related_column": other.location.column,
                    "related_byte_offset": other.location.byte_offset,
                    "also_triggers": also,
                });
                if exact.is_some() {
                    details["duplicate_of"] = other.id.as_ref().into();
                } else if conflict.is_some() {
                    details["quantity"] = serde_json::json!(current.quantity);
                    details["related_quantity"] = serde_json::json!(other.constraints.quantity);
                }
                findings.push(
                    Finding::new(
                        rule,
                        Severity::Warning,
                        message,
                        Location {
                            file: file.into(),
                            line: Some(app.location.line),
                            column: Some(app.location.column),
                            byte_offset: Some(app.location.byte_offset),
                            app_id: Some(app.app_id.clone()),
                        },
                    )
                    .with_details(details),
                );
            }
            // Keep the first example of an equivalent, unrecognized scope too.
            // It can support an overlap warning but never proves an exact duplicate.
            if exact.is_none()
                && !(current.unrecognized && group.iter().any(|r| *r.constraints == current))
            {
                group.others.push(Record::new(app, current, &mut self.pool));
            }
        }
    }
}

pub(super) fn run_rule(file: &str, apps: &[App], rule: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    CatalogIndex::default().check(file, apps, &mut findings);
    findings.retain(|f| f.rule_id.0 == rule);
    findings
}

pub struct OverlapCheck;

impl Check for OverlapCheck {
    fn name(&self) -> &'static str {
        "overlap"
    }

    fn run(&self, file: &str, apps: &[App]) -> Vec<Finding> {
        run_rule(file, apps, RuleId::FIT003)
    }
}
