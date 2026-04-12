use crate::commands::GitHubCli;

pub(crate) enum PrSyncIssueAction {
    AddLabel { issue_number: String, label: String },
    RemoveLabel { issue_number: String, label: String },
    Reopen { issue_number: String },
}

impl PrSyncIssueAction {
    pub(crate) fn apply(&self, github: &GitHubCli, repo: &str) -> Result<(), String> {
        match self {
            Self::AddLabel {
                issue_number,
                label,
            } => github.add_issue_label(repo, issue_number, label),
            Self::RemoveLabel {
                issue_number,
                label,
            } => github.remove_issue_label(repo, issue_number, label),
            Self::Reopen { issue_number } => github.reopen_issue(repo, issue_number),
        }
    }
}
