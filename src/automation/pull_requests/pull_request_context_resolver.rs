use std::process::Command;

use crate::automation::{BranchPolicy, PullRequestContext};
use crate::commands::CommandArgs;
use crate::constants::{
    FLAG_EXPECTED_HEAD, FLAG_GH_BASE, FLAG_GH_HEAD, FLAG_GH_REPO, FLAG_GH_TITLE, GIT_COMMAND,
};
use crate::forges::{ForgeConfigResolver, ForgeRuntime};
use crate::format::BaseUrl;
use crate::storage::BranchName;

pub(crate) struct PullRequestContextResolver<'a> {
    args: &'a CommandArgs,
}

impl<'a> PullRequestContextResolver<'a> {
    pub(crate) fn new(args: &'a CommandArgs) -> Self {
        Self { args }
    }

    pub(crate) fn resolve(&self) -> Result<Option<PullRequestContext>, String> {
        let runtime = ForgeRuntime::detect();
        let (forge, remote) = ForgeConfigResolver::new(self.args).resolve_target(runtime, true)?;

        let runtime_url = runtime.server_url().or_else(|| {
            runtime
                .kind()
                .and_then(|kind| kind.default_web_url())
                .map(str::to_string)
        });

        let target_is_runtime = runtime.kind() == Some(forge.kind())
            && runtime_url
                .as_deref()
                .and_then(|url| BaseUrl::parse(url).ok())
                .is_some_and(|url| &url == forge.web_url());

        let runtime_repository = if target_is_runtime {
            runtime.repository()
        } else {
            None
        };

        let repository = self
            .optional(FLAG_GH_REPO)
            .or_else(|| runtime_repository.clone())
            .or_else(|| {
                remote
                    .as_ref()
                    .map(|candidate| candidate.repository().to_string())
            })
            .ok_or_else(|| "Cannot resolve the target repository. Use --repo.".to_string())?;

        let target_is_runtime_repository =
            target_is_runtime && runtime_repository.as_deref() == Some(repository.as_str());

        let runtime_head = if target_is_runtime_repository {
            runtime.source_branch()
        } else {
            None
        };

        let head = match self.optional(FLAG_GH_HEAD) {
            Some(head) => head,

            None => match runtime_head.clone() {
                Some(head) => head,

                None if runtime == ForgeRuntime::Local => self.current_branch()?,

                None => {
                    return Err(
                        "Cannot resolve the source branch from the workflow event. Use --head."
                            .to_string(),
                    );
                }
            },
        };

        BranchName::validate(&head)?;

        let base = match self.optional(FLAG_GH_BASE) {
            Some(base) => base,

            None => {
                let Some(base) = BranchPolicy::pull_request_target(&head)? else {
                    return Ok(None);
                };

                base.to_string()
            }
        };

        BranchName::validate(&base)?;

        if head == base {
            return Err("Pull request branches must be different.".to_string());
        }

        let title = match self.optional(FLAG_GH_TITLE) {
            Some(title) => title,
            None => BranchPolicy::pull_request_title(&head)?,
        };

        let expected_head = self.optional(FLAG_EXPECTED_HEAD).or_else(|| {
            if target_is_runtime_repository && runtime_head.as_deref() == Some(head.as_str()) {
                runtime.expected_head()
            } else {
                None
            }
        });

        Ok(Some(PullRequestContext::new(
            forge,
            repository,
            head,
            base,
            title,
            expected_head,
        )))
    }

    fn current_branch(&self) -> Result<String, String> {
        let output = Command::new(GIT_COMMAND)
            .args(["branch", "--show-current"])
            .output()
            .map_err(|error| format!("Failed to inspect the current Git branch: {error}"))?;

        if !output.status.success() {
            return Err(format!(
                "Failed to inspect the current Git branch: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        let branch = String::from_utf8(output.stdout)
            .map_err(|error| format!("Current Git branch is not valid UTF-8: {error}"))?
            .trim()
            .to_string();

        if branch.is_empty() {
            return Err(
                "Detached HEAD cannot be used as an implicit pull request source. Use --head."
                    .to_string(),
            );
        }

        Ok(branch)
    }

    fn optional(&self, flag: &str) -> Option<String> {
        self.args
            .extract_flag_value(flag)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty() && !value.starts_with("--"))
    }
}
