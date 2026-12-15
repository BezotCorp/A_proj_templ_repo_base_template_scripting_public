use std::collections::{BTreeMap, BTreeSet};

use crate::forges::{NativeHierarchy, NativeParent};
use crate::records::{IssueParent, IssueRecord};

#[derive(Debug, Default)]
pub(crate) struct NativeRelationships {
    pending: BTreeMap<u64, u64>,
    matched: BTreeMap<u64, u64>,
    problems: BTreeMap<u64, BTreeSet<String>>,
}

impl NativeRelationships {
    pub(crate) fn compare(issues: &[IssueRecord], native: &NativeHierarchy) -> Self {
        let records = issues
            .iter()
            .map(|issue| (issue.metadata().number(), issue))
            .collect::<BTreeMap<_, _>>();

        let mut result = Self::default();
        let mut observed = BTreeMap::<u64, (u64, u64)>::new();

        for item in native.issues() {
            let number = item.number();

            if !records.contains_key(&number) {
                result.problem(
                    number,
                    "Native issue is absent from the stored inventory.".to_string(),
                );
            }

            if let NativeParent::Local(parent) = item.parent() {
                let counts = observed.entry(*parent).or_default();

                counts.0 += 1;

                if !item.is_open() {
                    counts.1 += 1;
                }
            }
        }

        for issue in issues {
            let number = issue.metadata().number();
            let relationships = issue.relationships();

            let Some(item) = native.issue(number) else {
                result.problem(
                    number,
                    "Stored issue is absent from the native inventory.".to_string(),
                );

                continue;
            };

            if item.is_open() != issue.metadata().is_open() {
                result.problem(
                    number,
                    "Native issue state differs from the stored inventory.".to_string(),
                );
            }

            let (total, completed) = observed.get(&number).copied().unwrap_or_default();

            if total != item.children() || completed != item.completed_children() {
                result.problem(
                    number,
                    format!(
                        "Incomplete native child inventory: observed {completed}/{total}, reported {}/{}.",
                        item.completed_children(),
                        item.children(),
                    ),
                );
            }

            match item.parent() {
                NativeParent::External {
                    repository,
                    number: parent,
                } => {
                    result.problem(
                        number,
                        format!("Protected external parent {repository}#{parent}."),
                    );
                }
                NativeParent::None => {
                    if let Some(parent) = relationships.active_parent() {
                        if parent == number {
                            result.problem(
                                number,
                                "An issue cannot be linked to itself.".to_string(),
                            );
                        } else if records.contains_key(&parent) && native.issue(parent).is_some() {
                            result.pending.insert(number, parent);
                        } else {
                            result.problem(
                                number,
                                format!("Cannot verify requested parent #{parent}."),
                            );
                        }
                    }
                }
                NativeParent::Local(parent) => {
                    if *parent == number {
                        result.problem(
                            number,
                            "Native issue references itself as parent.".to_string(),
                        );

                        continue;
                    }

                    if !records.contains_key(parent) || native.issue(*parent).is_none() {
                        result.problem(number, format!("Native parent #{parent} is unavailable."));

                        continue;
                    }

                    match relationships.parent() {
                        IssueParent::Unspecified => {
                            result.problem(
                                number,
                                format!(
                                    "Native parent #{parent} requires an explicit parent declaration."
                                ),
                            );

                            result.problem(
                                *parent,
                                format!("Native child #{number} has no parent declaration."),
                            );
                        }
                        IssueParent::Issue(declared)
                            if declared == *parent && !relationships.parent_was_deleted() =>
                        {
                            result.matched.insert(number, *parent);
                        }
                        declaration => {
                            result.problem(
                                number,
                                format!(
                                    "Declared parent {} conflicts with native parent #{parent}.",
                                    declaration.description(),
                                ),
                            );

                            result.problem(
                                *parent,
                                format!("Child #{number} has conflicting parent information."),
                            );

                            if let Some(declared) = relationships.active_parent() {
                                result.problem(
                                    declared,
                                    format!(
                                        "Declared child #{number} is linked to native parent #{parent}."
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }

        result
    }

    fn problem(&mut self, number: u64, message: String) {
        self.problems.entry(number).or_default().insert(message);
    }

    pub(crate) fn proposed_hierarchy<'a>(
        &self,
        issues: &'a [IssueRecord],
    ) -> Result<crate::automation::IssueHierarchy<'a>, String> {
        let proposed = Self {
            pending: BTreeMap::new(),
            matched: self.matched.clone(),
            problems: self.problems.clone(),
        };

        crate::automation::IssueHierarchy::build_with_native(issues, Some(&proposed))
    }

    pub(crate) fn pending(&self) -> &BTreeMap<u64, u64> {
        &self.pending
    }

    pub(crate) fn matched(&self) -> &BTreeMap<u64, u64> {
        &self.matched
    }

    pub(crate) fn problems(&self) -> &BTreeMap<u64, BTreeSet<String>> {
        &self.problems
    }
}
