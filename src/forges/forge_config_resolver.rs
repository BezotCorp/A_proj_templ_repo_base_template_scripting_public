use std::env;
use std::io::{self, IsTerminal, Write};

use crate::commands::CommandArgs;
use crate::constants::{
    ENV_FORGE, ENV_FORGE_URL, FLAG_FORGE, FLAG_FORGE_URL, FLAG_GH_REPO, FLAG_REMOTE,
};
use crate::forges::{ForgeConfig, ForgeKind, ForgeRuntime, RemoteCandidate};
use crate::format::BaseUrl;

pub(crate) struct ForgeConfigResolver<'a> {
    args: &'a CommandArgs,
}

impl<'a> ForgeConfigResolver<'a> {
    pub(crate) fn new(args: &'a CommandArgs) -> Self {
        Self { args }
    }

    pub(crate) fn resolve(&self) -> Result<ForgeConfig, String> {
        self.resolve_target(ForgeRuntime::detect(), false)
            .map(|(config, _)| config)
    }

    pub(crate) fn resolve_target(
        &self,
        runtime: ForgeRuntime,
        repository_required: bool,
    ) -> Result<(ForgeConfig, Option<RemoteCandidate>), String> {
        let explicit_kind = self
            .setting(FLAG_FORGE, ENV_FORGE)
            .map(|value| ForgeKind::parse(&value))
            .transpose()?;

        let explicit_url = self.setting(FLAG_FORGE_URL, ENV_FORGE_URL);

        let remote_needed = runtime == ForgeRuntime::Local
            && (self.optional(FLAG_REMOTE).is_some()
                || explicit_kind.is_none()
                || (explicit_url.is_none() && explicit_kind != Some(ForgeKind::Github))
                || (repository_required && self.optional(FLAG_GH_REPO).is_none()));

        let remote = if remote_needed {
            Some(self.resolve_remote()?)
        } else {
            None
        };

        let kind = match Self::resolve_kind(
            explicit_kind,
            runtime,
            remote.as_ref().and_then(RemoteCandidate::kind_hint),
        )? {
            Some(kind) => kind,
            None => {
                let candidate = remote
                    .as_ref()
                    .ok_or_else(|| "Cannot resolve the target forge.".to_string())?;

                self.prompt_forge_kind(candidate)?
            }
        };

        if let Some(candidate) = remote.as_ref() {
            if candidate.kind_hint().is_some_and(|hint| hint != kind) {
                return Err(format!(
                    "Git remote '{}' does not match the selected forge provider.",
                    candidate.name(),
                ));
            }
        }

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

                    None if kind == ForgeKind::Github && remote.is_none() => kind
                        .default_web_url()
                        .ok_or_else(|| "Cannot resolve the GitHub instance URL.".to_string())?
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

        if let Some(candidate) = remote.as_ref() {
            if let Some(remote_url) = candidate.web_url() {
                let selected_url = BaseUrl::parse(&web_url)?;
                let remote_url = BaseUrl::parse(remote_url)?;

                if selected_url != remote_url {
                    return Err(format!(
                        "Git remote '{}' belongs to a different forge instance.",
                        candidate.name(),
                    ));
                }
            }
        }

        let config = ForgeConfig::from_target(kind, &web_url)?;

        Ok((config, remote))
    }

    pub(crate) fn resolve_kind(
        explicit: Option<ForgeKind>,
        runtime: ForgeRuntime,
        remote: Option<ForgeKind>,
    ) -> Result<Option<ForgeKind>, String> {
        if let Some(kind) = explicit {
            return Ok(Some(kind));
        }

        if let Some(kind) = runtime.kind() {
            return Ok(Some(kind));
        }

        Ok(remote)
    }

    fn resolve_remote(&self) -> Result<RemoteCandidate, String> {
        let candidates = RemoteCandidate::discover()?;

        if candidates.is_empty() {
            return Err(
                "No Git fetch remote is available. Use --forge and --forge-url.".to_string(),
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

            if input.is_empty() {
                return Err("Interactive selection was interrupted.".to_string());
            }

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
