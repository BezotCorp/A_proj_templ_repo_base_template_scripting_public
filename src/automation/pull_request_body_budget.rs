use crate::defaults::PR_BODY_MAX_BYTES;

pub(crate) struct PullRequestBodyBudget;

impl PullRequestBodyBudget {
    pub(crate) fn validate(body: &str) -> Result<(), String> {
        if body.len() > PR_BODY_MAX_BYTES {
            return Err(format!(
                "Pull request body requires {} bytes, exceeding the configured limit of {} bytes.",
                body.len(),
                PR_BODY_MAX_BYTES,
            ));
        }

        Ok(())
    }

    pub(crate) fn compose(
        required: &str,
        key_changes: &str,
        footprint: &str,
        compact_footprint: &str,
    ) -> Result<String, String> {
        Self::validate(required)?;

        let compact_changes = Self::compact_key_changes(key_changes);

        let candidates = [
            (key_changes, footprint),
            (key_changes, compact_footprint),
            (compact_changes.as_str(), compact_footprint),
            (
                "- Detailed commit subjects omitted to preserve the description size limit.",
                compact_footprint,
            ),
            (
                "- Detailed commit subjects omitted to preserve the description size limit.",
                "- Detailed file statistics omitted to preserve the description size limit.",
            ),
        ];

        for (changes, files) in candidates {
            let body = format!(
                "{required}\n\n### Key Changes\n\n{changes}\n\n#### Change Footprint\n\n{files}"
            );

            if body.len() <= PR_BODY_MAX_BYTES {
                return Ok(body);
            }
        }

        Err(format!(
            "Required pull request sections cannot fit within the configured {PR_BODY_MAX_BYTES}-byte limit."
        ))
    }

    fn compact_key_changes(changes: &str) -> String {
        let mut lines = Vec::new();
        let mut heading = None;
        let mut count = 0usize;

        for line in changes.lines() {
            if let Some(title) = line.strip_prefix("#### ") {
                if let Some(previous) = heading.take()
                    && count > 0
                {
                    lines.push(format!("- {previous}: {count}"));
                }

                heading = Some(title);
                count = 0;
            } else if line.starts_with("- ") {
                count += 1;
            }
        }

        if let Some(previous) = heading
            && count > 0
        {
            lines.push(format!("- {previous}: {count}"));
        }

        if lines.is_empty() {
            return "- Detailed commit subjects omitted.".to_string();
        }

        lines.push(String::new());
        lines.push(
            "Detailed commit subjects omitted to preserve the description size limit.".to_string(),
        );

        lines.join("\n")
    }
}
