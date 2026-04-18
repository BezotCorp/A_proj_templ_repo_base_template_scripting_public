use crate::commands::GitHubCli;

pub(crate) struct MilestoneSummary {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) open_issues: u64,
}

impl MilestoneSummary {
    pub(crate) fn list_open_milestones(
        repo: &str,
        github_cli: &GitHubCli,
    ) -> Result<Vec<Self>, String> {
        let output = github_cli.read_api(&[
            &format!("repos/{repo}/milestones?state=open"),
            "--paginate",
            "--jq",
            ".[] | [.number, (.title // \"\"), (.open_issues // 0)] | @tsv",
        ])?;

        let mut milestones = Vec::new();

        for line in output.lines() {
            let mut parts = line.split('\t');
            let Some(number) = parts.next().and_then(|value| value.parse::<u64>().ok()) else {
                continue;
            };
            let title = parts.next().unwrap_or("").to_string();
            let open_issues = parts
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);

            milestones.push(Self {
                number,
                title,
                open_issues,
            });
        }

        Ok(milestones)
    }
}
