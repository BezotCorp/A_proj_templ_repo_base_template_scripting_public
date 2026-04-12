use crate::commands::{CommandArgs, GitHubCli, PrSyncRefs, ReferenceKind};
use crate::defaults;

pub(crate) struct PrSyncRefsResolver;

impl PrSyncRefsResolver {
    pub(crate) fn resolve(args: &CommandArgs, github: &GitHubCli) -> Result<PrSyncRefs, String> {
        let repo = args.resolve_repo()?;
        let pr = args
            .extract_reference_number(defaults::FLAG_GH_PR, Some(ReferenceKind::PullRequest))
            .ok_or_else(|| "Invalid or missing pr.".to_string())?;
        let pr_number = pr.as_string();
        let mut target_branch = args
            .extract_flag_value_or(defaults::FLAG_GH_BASE, "")
            .to_string();
        let mut origin_branch = args
            .extract_flag_value_or(defaults::FLAG_GH_HEAD, "")
            .to_string();

        if target_branch.is_empty() || origin_branch.is_empty() {
            let (resolved_target_branch, resolved_origin_branch) =
                Self::read_pr_refs(github, &repo, &pr_number)?;
            if target_branch.is_empty() {
                target_branch = resolved_target_branch;
            }
            if origin_branch.is_empty() {
                origin_branch = resolved_origin_branch;
            }
        }

        if target_branch.is_empty() || origin_branch.is_empty() {
            return Err(format!(
                "{}#{}.",
                defaults::UNABLE_TO_RESOLVE_BASE_HEAD_REFS,
                pr_number
            ));
        }

        Ok(PrSyncRefs {
            repo,
            pr_number,
            origin_branch,
            target_branch,
        })
    }

    pub(crate) fn read_pr_refs(
        github: &GitHubCli,
        repo: &str,
        pr_number: &str,
    ) -> Result<(String, String), String> {
        let details = github.read_pull_request_details(repo, pr_number)?;
        Ok((details.base_ref_name, details.head_ref_name))
    }
}
