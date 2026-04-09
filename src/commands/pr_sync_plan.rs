#[allow(dead_code)]
pub(crate) struct PrSyncCommentUpsert {
    pub(crate) marker: String,
    pub(crate) body: String,
}

#[allow(dead_code)]
pub(crate) struct PrSyncPlan {
    pub(crate) next_body: Option<String>,
    pub(crate) labels_to_add: Vec<String>,
    pub(crate) labels_to_remove: Vec<String>,
    pub(crate) comments_to_upsert: Vec<PrSyncCommentUpsert>,
    pub(crate) guard_errors: Vec<String>,
}

impl PrSyncPlan {
    pub(crate) fn new() -> Self {
        Self {
            next_body: None,
            labels_to_add: Vec::new(),
            labels_to_remove: Vec::new(),
            comments_to_upsert: Vec::new(),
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

    pub(crate) fn with_guard_error(mut self, error: String) -> Self {
        self.guard_errors.push(error);
        self
    }
}
