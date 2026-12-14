/// A repository mutation requested by an automation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    UpdatePullRequestBody {
        number: u64,
        body: String,
    },
    UpsertIssueComment {
        number: u64,
        marker: String,
        body: String,
    },
    ReopenIssue {
        number: u64,
    },
    RemoveIssueLabel {
        number: u64,
        label: String,
    },
}
