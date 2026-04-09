pub(crate) enum PrSyncIssueAction {
    AddLabel { issue_number: String, label: String },
    RemoveLabel { issue_number: String, label: String },
    Reopen { issue_number: String },
}
