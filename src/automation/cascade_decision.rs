use std::collections::BTreeMap;

use crate::automation::{CascadeTransition, IssueProgress};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CascadeDecision {
    number: u64,
    transition: CascadeTransition,
    progress: IssueProgress,
    expected_requirements: BTreeMap<u64, bool>,
}

impl CascadeDecision {
    pub(crate) fn new(
        number: u64,
        transition: CascadeTransition,
        progress: IssueProgress,
        expected_requirements: BTreeMap<u64, bool>,
    ) -> Self {
        Self {
            number,
            transition,
            progress,
            expected_requirements,
        }
    }

    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn transition(&self) -> CascadeTransition {
        self.transition
    }

    pub(crate) fn progress(&self) -> &IssueProgress {
        &self.progress
    }

    pub(crate) fn expected_requirements(&self) -> &BTreeMap<u64, bool> {
        &self.expected_requirements
    }
}
