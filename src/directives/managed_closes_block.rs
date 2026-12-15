use crate::defaults::{AUTO_CLOSES_END, AUTO_CLOSES_START};
use crate::records::{IssueRecord, PullRequestRecord};

/// The block of `Closes #n` lines the automation maintains in a pull request body.
pub(crate) struct ManagedClosesBlock {
    issues: Vec<u64>,
}

impl ManagedClosesBlock {
    /// The issues a pull request is "part of" and that it may close on its own: those
    /// whose single assignee is the pull request author.
    pub(crate) fn for_pull_request<'a>(
        pull_request: &PullRequestRecord,
        issue_lookup: impl Fn(u64) -> Option<&'a IssueRecord>,
    ) -> Self {
        let author = pull_request.metadata().author();

        let issues = pull_request
            .part_of_refs()
            .iter()
            .filter_map(|reference| reference.strip_prefix('#'))
            .filter_map(|number| number.parse::<u64>().ok())
            .filter(|number| {
                let (Some(author), Some(issue)) = (author, issue_lookup(*number)) else {
                    return false;
                };

                matches!(issue.metadata().assignees(), [only] if *only == author)
            })
            .collect();

        Self { issues }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    /// `body` with this block inserted, or replaced when the body already has one.
    /// Refuses a body with a half-written block rather than overwriting it.
    pub(crate) fn apply_to(&self, body: &str) -> Result<String, String> {
        let managed = self.render();

        match (body.find(AUTO_CLOSES_START), body.find(AUTO_CLOSES_END)) {
            (Some(start), Some(end)) if end >= start => {
                let end = end + AUTO_CLOSES_END.len();
                Ok(format!("{}{}{}", &body[..start], managed, &body[end..]))
            }
            (None, None) if body.trim().is_empty() => Ok(managed),
            (None, None) => Ok(format!("{}\n\n{}", body.trim_end(), managed)),
            _ => Err(
                "PR body contains an incomplete auto-closes managed block; refusing to overwrite it."
                    .to_string(),
            ),
        }
    }

    pub(crate) fn synchronize(&self, body: &str) -> Result<String, String> {
        let start_count = body.matches(AUTO_CLOSES_START).count();
        let end_count = body.matches(AUTO_CLOSES_END).count();

        if start_count != end_count || start_count > 1 {
            return Err("Invalid automatic closure block boundaries.".to_string());
        }

        if !self.is_empty() {
            return self.apply_to(body);
        }

        if start_count == 0 {
            return Ok(body.to_string());
        }

        let start = body
            .find(AUTO_CLOSES_START)
            .ok_or_else(|| "Missing automatic closure block start.".to_string())?;

        let end = body
            .find(AUTO_CLOSES_END)
            .ok_or_else(|| "Missing automatic closure block end.".to_string())?;

        if end < start {
            return Err("Invalid automatic closure block order.".to_string());
        }

        let end = end + AUTO_CLOSES_END.len();

        let previous = body[..start].trim_end_matches(['\r', '\n']);
        let following = body[end..].trim_start_matches(['\r', '\n']);

        match (previous.is_empty(), following.is_empty()) {
            (true, true) => Ok(String::new()),
            (true, false) => Ok(following.to_string()),
            (false, true) => Ok(previous.to_string()),
            (false, false) => {
                let newline = if body.contains("\r\n") { "\r\n" } else { "\n" };

                Ok(format!("{previous}{newline}{newline}{following}"))
            }
        }
    }

    fn render(&self) -> String {
        let lines = self
            .issues
            .iter()
            .map(|issue| format!("Closes #{issue}\n"))
            .collect::<String>();

        format!("{AUTO_CLOSES_START}\n### Auto-managed Issue Closures\n{lines}{AUTO_CLOSES_END}")
    }
}
