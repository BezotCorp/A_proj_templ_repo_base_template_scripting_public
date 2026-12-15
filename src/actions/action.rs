/// A repository mutation requested by an automation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    CloseMilestone {
        number: u64,
        id: u64,
    },
    TransitionHierarchyIssue {
        number: u64,
        open: bool,
        relationships: crate::records::IssueRelationships,
        requirements: std::collections::BTreeMap<u64, bool>,
    },
    LinkIssueParent {
        child: u64,
        parent: u64,
        child_id: String,
        parent_id: String,
    },
    MergePullRequest {
        number: u64,
        expected_head: String,
    },
    CreatePullRequest {
        title: String,
        base: String,
        head: String,
        body: String,
        allow_to_merge: bool,
    },
    MarkPullRequestReady {
        number: u64,
        expected_head: String,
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
