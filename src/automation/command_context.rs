use crate::cli::CommandArgs;
use crate::commands::GitCli;
use crate::forges::GithubApi;

pub(crate) struct CommandContext {
    args: CommandArgs,
    github: GithubApi,
    git: GitCli,
}

impl CommandContext {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GithubApi::new(),
            git: GitCli::new(),
        }
    }

    pub(crate) fn args(&self) -> &CommandArgs {
        &self.args
    }

    pub(crate) fn git(&self) -> &GitCli {
        &self.git
    }

    pub(crate) fn github(&self) -> &GithubApi {
        &self.github
    }
}
