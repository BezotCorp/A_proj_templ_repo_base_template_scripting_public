use std::collections::BTreeMap;

use crate::automation::IssueProgress;
use crate::records::IssueRecord;

pub(crate) struct MilestoneProgress {
    id: u64,
    title: String,
    closed: bool,
    progress: IssueProgress,
    inconsistent: bool,
}

impl MilestoneProgress {
    pub(crate) fn collect(issues: &[IssueRecord]) -> BTreeMap<u64, Self> {
        let mut milestones = BTreeMap::new();

        for issue in issues {
            let Some(milestone) = issue.milestone() else {
                continue;
            };

            let entry = milestones.entry(milestone.id()).or_insert_with(|| Self {
                id: milestone.id(),
                title: milestone.title().to_string(),
                closed: milestone.is_closed(),
                progress: IssueProgress::default(),
                inconsistent: false,
            });

            if entry.title != milestone.title() || entry.closed != milestone.is_closed() {
                entry.inconsistent = true;
            }

            entry
                .progress
                .record(issue.metadata().number(), Some(issue.metadata().is_open()));
        }

        milestones
    }

    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed
    }

    pub(crate) fn progress(&self) -> &IssueProgress {
        &self.progress
    }

    pub(crate) fn inconsistent(&self) -> bool {
        self.inconsistent
    }
}
