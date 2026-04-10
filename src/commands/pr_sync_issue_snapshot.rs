use crate::commands::IssueDetails;

pub(crate) struct PrSyncIssueSnapshot {
    #[allow(dead_code)]
    pub(crate) number: String,
    pub(crate) details: IssueDetails,
    pub(crate) has_done_in_dev_label: bool,
}

impl PrSyncIssueSnapshot {
    pub(crate) fn is_open(&self) -> bool {
        self.details.state == "OPEN"
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.details.state == "CLOSED"
    }

    pub(crate) fn assignees(&self) -> &[String] {
        &self.details.assignees
    }

    pub(crate) fn has_label(&self, label: &str) -> bool {
        self.details.labels.iter().any(|existing| existing == label)
    }
}
