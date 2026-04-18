use crate::commands::{CommandArgs, GitCli, GitHubCli};

pub(crate) struct CommonContext {
    pub(crate) args: CommandArgs,
    pub(crate) github: GitHubCli,
    pub(crate) git: GitCli,
}

impl CommonContext {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GitHubCli,
            git: GitCli,
        }
    }
}
