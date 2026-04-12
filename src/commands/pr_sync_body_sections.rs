use crate::commands::{
    GitCli, PrSyncChangeFootprintSection, PrSyncContext, PrSyncIssueOutcomesSection,
    PrSyncKeyChangesSection, PullRequestCommit,
};

pub(crate) struct PrSyncBodySections;

impl PrSyncBodySections {
    pub(crate) fn build_issue_outcomes_section(context: &PrSyncContext) -> Result<String, String> {
        PrSyncIssueOutcomesSection::build(context)
    }

    pub(crate) fn build_key_changes_section(commits: &[PullRequestCommit]) -> String {
        PrSyncKeyChangesSection::build(commits)
    }

    pub(crate) fn build_change_footprint_section(
        context: &PrSyncContext,
        git: &GitCli,
    ) -> Result<String, String> {
        PrSyncChangeFootprintSection::build(context, git)
    }
}
