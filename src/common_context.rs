use crate::commands::{CommandArgs, GitCli, GithubCli};

pub(crate) struct CommonContext {
    pub(crate) args: CommandArgs,
    pub(crate) github: GithubCli,
    pub(crate) git: GitCli,
}

impl CommonContext {
    pub(crate) fn new(args: CommandArgs) -> Self {
        Self {
            args,
            github: GithubCli,
            git: GitCli,
        }
    }
}
