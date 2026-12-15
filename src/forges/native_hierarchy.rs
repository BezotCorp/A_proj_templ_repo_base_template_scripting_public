use std::collections::{BTreeMap, BTreeSet};

use crate::forges::{ForgeError, NativeIssue};

#[derive(Debug, Default)]
pub(crate) struct NativeHierarchy {
    issues: BTreeMap<u64, NativeIssue>,
    identifiers: BTreeSet<String>,
}

impl NativeHierarchy {
    pub(crate) fn insert(&mut self, issue: NativeIssue) -> Result<(), ForgeError> {
        let number = issue.number();

        if self.issues.contains_key(&number) {
            return Err(ForgeError::malformed(format!(
                "Duplicate native issue #{number}"
            )));
        }

        if !self.identifiers.insert(issue.node_id().to_string()) {
            return Err(ForgeError::malformed(format!(
                "Duplicate native node identifier for issue #{number}"
            )));
        }

        self.issues.insert(number, issue);

        Ok(())
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&NativeIssue> {
        self.issues.get(&number)
    }

    pub(crate) fn issues(&self) -> impl Iterator<Item = &NativeIssue> {
        self.issues.values()
    }

    pub(crate) fn len(&self) -> usize {
        self.issues.len()
    }
}
