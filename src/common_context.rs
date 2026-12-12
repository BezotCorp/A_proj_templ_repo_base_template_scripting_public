use crate::commands::{CommandArgs, GitCli, GithubCli};

pub(crate) struct CommonContext {
    args: CommandArgs,
    github: GithubCli,
    git: GitCli,
}

impl CommonContext {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GithubCli::new(),
            git: GitCli::new(),
        }
    }

    pub(crate) fn args(&self) -> &CommandArgs {
        &self.args
    }

    pub(crate) fn git(&self) -> &GitCli {
        &self.git
    }

    pub(crate) fn github(&self) -> &GithubCli {
        &self.github
    }
}
