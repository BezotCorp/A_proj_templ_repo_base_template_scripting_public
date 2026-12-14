use crate::automation::{BreakingChangeAnalysis, BreakingScopeResolver};
use crate::commands::GitCli;
use crate::records::CommitRecord;

/// Builds and replaces the managed validation section of a pull request.
pub(crate) struct ValidationGate;

impl ValidationGate {
    const HEADING: &str = "### Validation Gate";

    pub(crate) fn render(
        commits: &[CommitRecord],
        git: &GitCli,
        worktree: &str,
    ) -> Result<String, String> {
        let mut resolver = BreakingScopeResolver::new(git, worktree);

        BreakingChangeAnalysis::analyze(commits, &mut resolver).map(|analysis| analysis.render())
    }

    pub(crate) fn replace(body: &str, gate: &str) -> Result<String, String> {
        if gate.lines().next() != Some(Self::HEADING) {
            return Err("Invalid validation gate heading.".to_string());
        }

        let newline = if body.contains("\r\n") { "\r\n" } else { "\n" };
        let gate = gate
            .replace("\r\n", "\n")
            .trim_end_matches('\n')
            .replace('\n', newline);

        let mut start = None;
        let mut end = None;
        let mut outcome = None;
        let mut offset = 0usize;
        let mut fence: Option<(char, usize)> = None;

        for line in body.split_inclusive('\n') {
            let text = line.trim_end_matches(['\r', '\n']);
            let trimmed = text.trim_start();

            if let Some((character, length)) = fence {
                let count = trimmed
                    .chars()
                    .take_while(|current| *current == character)
                    .count();

                if count >= length && trimmed[count..].trim().is_empty() {
                    fence = None;
                }

                offset += line.len();
                continue;
            }

            if let Some(character @ ('`' | '~')) = trimmed.chars().next() {
                let length = trimmed
                    .chars()
                    .take_while(|current| *current == character)
                    .count();

                if length >= 3 {
                    fence = Some((character, length));
                    offset += line.len();
                    continue;
                }
            }

            if text.trim_end() == Self::HEADING {
                if start.is_some() {
                    return Err("Multiple Validation Gate sections found.".to_string());
                }

                start = Some(offset);
            } else if Self::is_boundary(text) {
                if text.trim_end() == "### Issue Outcomes" && outcome.is_none() {
                    outcome = Some(offset);
                }

                if start.is_some() && end.is_none() {
                    end = Some(offset);
                }
            }

            offset += line.len();
        }

        if fence.is_some() {
            return Err("Unclosed Markdown code fence in pull request body.".to_string());
        }

        match start {
            Some(start) => {
                let end = end.unwrap_or(body.len());
                let prefix = &body[..start];
                let suffix = &body[end..];

                if suffix.is_empty() {
                    let trailing = if body.ends_with('\n') { newline } else { "" };

                    Ok(format!("{prefix}{gate}{trailing}"))
                } else {
                    Ok(format!("{prefix}{gate}{newline}{newline}{suffix}"))
                }
            }
            None => {
                if let Some(position) = outcome {
                    let prefix = &body[..position];
                    let suffix = &body[position..];

                    return Ok(format!("{prefix}{gate}{newline}{newline}{suffix}"));
                }

                if body.is_empty() {
                    return Ok(gate);
                }

                let separator = if body.ends_with(&format!("{newline}{newline}")) {
                    ""
                } else if body.ends_with('\n') {
                    newline
                } else {
                    return Ok(format!("{body}{newline}{newline}{gate}"));
                };

                Ok(format!("{body}{separator}{gate}"))
            }
        }
    }

    fn is_boundary(line: &str) -> bool {
        let level = line
            .chars()
            .take_while(|character| *character == '#')
            .count();

        (1..=3).contains(&level) && line[level..].starts_with([' ', '\t'])
    }
}
