pub(crate) struct DirectiveConflict {
    issue: String,
    reason: &'static str,
}

impl DirectiveConflict {
    pub(crate) fn new(issue: String, reason: &'static str) -> Self {
        Self { issue, reason }
    }

    pub(crate) fn issue(&self) -> &str {
        &self.issue
    }

    pub(crate) fn reason(&self) -> &str {
        self.reason
    }
}
