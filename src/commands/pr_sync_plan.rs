#[allow(dead_code)]
pub(crate) struct PrSyncCommentUpsert {
    pub(crate) marker: String,
    pub(crate) body: String,
}

#[allow(dead_code)]
pub(crate) struct PrSyncIssueLabelMutation {
    pub(crate) issue_number: String,
    pub(crate) label: String,
    pub(crate) remove: bool,
}

#[allow(dead_code)]
pub(crate) struct PrSyncPlan {
    pub(crate) next_body: Option<String>,
    pub(crate) labels_to_add: Vec<String>,
    pub(crate) comments_to_upsert: Vec<PrSyncCommentUpsert>,
    pub(crate) issue_labels: Vec<PrSyncIssueLabelMutation>,
    pub(crate) issues_to_reopen: Vec<String>,
    pub(crate) guard_errors: Vec<String>,
}

impl PrSyncPlan {
    pub(crate) fn new() -> Self {
        Self {
            next_body: None,
            labels_to_add: Vec::new(),
            comments_to_upsert: Vec::new(),
            issue_labels: Vec::new(),
            issues_to_reopen: Vec::new(),
            guard_errors: Vec::new(),
        }
    }

    pub(crate) fn with_body(mut self, body: String) -> Self {
        self.next_body = Some(body);
        self
    }

    pub(crate) fn with_label_to_add(mut self, label: impl Into<String>) -> Self {
        self.labels_to_add.push(label.into());
        self
    }

    pub(crate) fn with_labels_to_add<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.labels_to_add
            .extend(labels.into_iter().map(Into::into));
        self
    }

    pub(crate) fn with_comment_upsert(mut self, marker: String, body: String) -> Self {
        self.comments_to_upsert
            .push(PrSyncCommentUpsert { marker, body });
        self
    }

    pub(crate) fn with_issue_label_to_add(
        mut self,
        issue_number: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        self.issue_labels.push(PrSyncIssueLabelMutation {
            issue_number: issue_number.into(),
            label: label.into(),
            remove: false,
        });
        self
    }

    pub(crate) fn with_guard_error(mut self, error: String) -> Self {
        self.guard_errors.push(error);
        self
    }

    pub(crate) fn with_issue_label(
        mut self,
        issue_number: impl Into<String>,
        label: impl Into<String>,
        remove: bool,
    ) -> Self {
        self.issue_labels.push(PrSyncIssueLabelMutation {
            issue_number: issue_number.into(),
            label: label.into(),
            remove,
        });
        self
    }

    pub(crate) fn with_issue_label_to_remove(
        self,
        issue_number: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        self.with_issue_label(issue_number, label, true)
    }

    pub(crate) fn with_issue_to_reopen(mut self, issue_number: impl Into<String>) -> Self {
        self.issues_to_reopen.push(issue_number.into());
        self
    }
}
