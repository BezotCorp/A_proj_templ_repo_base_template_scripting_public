use std::env;
use std::io::{self, IsTerminal, Write};
use std::process::Command;

use crate::automation::{BranchPolicy, PullRequestContext};
use crate::cli::CommandArgs;
use crate::constants::{
    ENV_FORGE, ENV_FORGE_URL, FLAG_EXPECTED_HEAD, FLAG_FORGE, FLAG_FORGE_URL, FLAG_GH_BASE,
    FLAG_GH_HEAD, FLAG_GH_REPO, FLAG_GH_TITLE, FLAG_REMOTE, GIT_COMMAND,
};
use crate::forges::{ForgeConfig, ForgeKind, ForgeRuntime, RemoteCandidate};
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

        let explicit_kind = self
            .setting(FLAG_FORGE, ENV_FORGE)
            .map(|value| ForgeKind::parse(Some(&value)))
            .transpose()?;

        let explicit_url = self.setting(FLAG_FORGE_URL, ENV_FORGE_URL);
        let explicit_repository = self.optional(FLAG_GH_REPO);
        let explicit_head = self.optional(FLAG_GH_HEAD);

        let remote_needed = runtime == ForgeRuntime::Local
            && (explicit_kind.is_none()
                || explicit_repository.is_none()
                || (explicit_url.is_none() && explicit_kind != Some(ForgeKind::Github)));

        let remote = if remote_needed {
            Some(self.resolve_remote()?)
        } else {
            None
        };

        let kind = match explicit_kind {
            Some(kind) => kind,
            None => match runtime.kind() {
                Some(kind) => kind,
                None => match remote.as_ref().and_then(RemoteCandidate::kind_hint) {
                    Some(kind) => kind,
                    None => {
                        let remote = remote
                            .as_ref()
                            .ok_or_else(|| "Cannot resolve the target forge.".to_string())?;

                        self.prompt_forge_kind(remote)?
                    }
                },
            },
        };

        let target_is_runtime = explicit_kind.is_none()
            || runtime
                .kind()
                .is_some_and(|runtime_kind| runtime_kind == kind);

        let web_url = match explicit_url {
            Some(url) => url,
            None if runtime != ForgeRuntime::Local && target_is_runtime => runtime
                .server_url()
                .or_else(|| kind.default_web_url().map(str::to_string))
                .ok_or_else(|| {
                    format!(
                        "Cannot resolve the {} instance URL from the workflow runtime.",
                        kind.label()
                    )
                })?,
            None if runtime == ForgeRuntime::Local => {
                match remote.as_ref().and_then(RemoteCandidate::web_url) {
                    Some(url) => url.to_string(),
                    None if kind == ForgeKind::Github => kind
                        .default_web_url()
                        .expect("GitHub has a default instance")
                        .to_string(),
                    None => {
                        let remote = remote.as_ref().ok_or_else(|| {
                            "Cannot resolve the local forge instance.".to_string()
                        })?;

                        self.prompt_forge_url(remote)?
                    }
                }
            }
            None => kind.default_web_url().map(str::to_string).ok_or_else(|| {
                format!(
                    "Cross-forge targeting of {} requires --forge-url.",
                    kind.label()
                )
            })?,
        };

        let repository = explicit_repository
            .or_else(|| runtime.repository())
            .or_else(|| {
                remote
                    .as_ref()
                    .map(|candidate| candidate.repository().to_string())
            })
            .ok_or_else(|| "Cannot resolve the target repository. Use --repo.".to_string())?;

        let head = match explicit_head {
            Some(head) => head,
            None => match runtime.source_branch() {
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

        let expected_head = match self.optional(FLAG_EXPECTED_HEAD) {
            Some(value) => Some(value),
            None if target_is_runtime => runtime.expected_head(),
            None => None,
        };

        let forge = ForgeConfig::from_target(kind, &web_url)?;

        Ok(Some(PullRequestContext::new(
            forge,
            repository,
            head,
            base,
            title,
            expected_head,
        )))
    }

    fn resolve_remote(&self) -> Result<RemoteCandidate, String> {
        let candidates = RemoteCandidate::discover()?;

        if candidates.is_empty() {
            return Err(
                "No Git fetch remote is available. Use --forge, --forge-url and --repo."
                    .to_string(),
            );
        }

        if let Some(name) = self.optional(FLAG_REMOTE) {
            return candidates
                .into_iter()
                .find(|candidate| candidate.name() == name)
                .ok_or_else(|| format!("Git remote '{name}' does not exist."));
        }

        if candidates.len() == 1 {
            return candidates
                .into_iter()
                .next()
                .ok_or_else(|| "No Git remote candidate found.".to_string());
        }

        if !Self::interactive() {
            let names = candidates
                .iter()
                .map(RemoteCandidate::name)
                .collect::<Vec<_>>()
                .join(", ");

            return Err(format!(
                "Multiple Git remotes are available ({names}). Use --remote <name>."
            ));
        }

        eprintln!("Multiple Git remotes are available:");
        eprintln!();

        for (index, candidate) in candidates.iter().enumerate() {
            eprintln!("  {}) {}", index + 1, candidate.display());
        }

        eprintln!();

        let index = Self::choice("Select the forge remote", candidates.len())?;

        candidates
            .into_iter()
            .nth(index)
            .ok_or_else(|| "Invalid Git remote selection.".to_string())
    }

    fn prompt_forge_kind(&self, remote: &RemoteCandidate) -> Result<ForgeKind, String> {
        if !Self::interactive() {
            return Err(format!(
                "Cannot identify whether remote '{}' on '{}' is GitHub or Gitea. Use --forge github|gitea.",
                remote.name(),
                remote.host(),
            ));
        }

        eprintln!(
            "Remote '{}' uses an unknown forge host '{}'.",
            remote.name(),
            remote.host(),
        );
        eprintln!();
        eprintln!("  1) GitHub");
        eprintln!("  2) Gitea");
        eprintln!();

        match Self::choice("Select the forge provider", 2)? {
            0 => Ok(ForgeKind::Github),
            1 => Ok(ForgeKind::Gitea),
            _ => Err("Invalid forge selection.".to_string()),
        }
    }

    fn prompt_forge_url(&self, remote: &RemoteCandidate) -> Result<String, String> {
        if !Self::interactive() {
            return Err(format!(
                "Cannot derive the web URL for remote '{}'. Use --forge-url.",
                remote.name(),
            ));
        }

        let suggested = format!("https://{}", remote.host());

        eprint!("Forge URL [{suggested}]: ");
        io::stderr()
            .flush()
            .map_err(|error| format!("Failed to flush terminal prompt: {error}"))?;

        let mut input = String::new();

        io::stdin()
            .read_line(&mut input)
            .map_err(|error| format!("Failed to read terminal input: {error}"))?;

        let input = input.trim();

        if input.is_empty() {
            Ok(suggested)
        } else {
            Ok(input.to_string())
        }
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

    fn setting(&self, flag: &str, variable: &str) -> Option<String> {
        self.optional(flag).or_else(|| {
            env::var(variable)
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        })
    }

    fn choice(prompt: &str, count: usize) -> Result<usize, String> {
        loop {
            eprint!("{prompt} [1-{count}]: ");

            io::stderr()
                .flush()
                .map_err(|error| format!("Failed to flush terminal prompt: {error}"))?;

            let mut input = String::new();

            io::stdin()
                .read_line(&mut input)
                .map_err(|error| format!("Failed to read terminal input: {error}"))?;

            let Ok(value) = input.trim().parse::<usize>() else {
                eprintln!("Enter a number between 1 and {count}.");
                continue;
            };

            if (1..=count).contains(&value) {
                return Ok(value - 1);
            }

            eprintln!("Enter a number between 1 and {count}.");
        }
    }

    fn interactive() -> bool {
        io::stdin().is_terminal() && io::stderr().is_terminal()
    }
}
