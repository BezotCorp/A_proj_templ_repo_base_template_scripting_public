/// A repository mutation requested by an automation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    MergePullRequest {
        number: u64,
        expected_head: String,
    },
    CreatePullRequest {
        title: String,
        base: String,
        head: String,
        body: String,
    },
    AddIssueLabel {
        number: u64,
        label: String,
    },
    UpdatePullRequestBody {
        number: u64,
        body: String,
    },
    UpsertIssueComment {
        number: u64,
        marker: String,
        body: String,
    },
    UpdateExistingIssueComment {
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
