use crate::defaults::{AUTO_CLOSES_END, AUTO_CLOSES_START, END_MARKER, START_MARKER};

pub(crate) struct DirectiveSources;

impl DirectiveSources {
    const INPUT_START: &'static str = "<!-- issue-inputs:start -->";
    const INPUT_END: &'static str = "<!-- issue-inputs:end -->";

    pub(crate) fn generated(body: &str) -> bool {
        let normalized = body.replace("\r\n", "\n");

        normalized.starts_with("### Description\n\nThis pull request merges the `")
            && normalized.contains("\n### Validation Gate\n")
            && normalized.contains("\n### Issue Outcomes\n")
            && normalized.contains("\n### Key Changes\n")
            && normalized.contains("\n#### Change Footprint\n")
    }

    fn block<'a>(body: &'a str, start: &str, end: &str) -> Result<Option<&'a str>, String> {
        let starts = body.matches(start).count();
        let ends = body.matches(end).count();

        if starts == 0 && ends == 0 {
            return Ok(None);
        }

        if starts != 1 || ends != 1 {
            return Err(format!("Invalid managed block boundaries for {start}."));
        }

        let begin = body
            .find(start)
            .ok_or_else(|| format!("Missing block start {start}."))?;

        let finish = body
            .find(end)
            .ok_or_else(|| format!("Missing block end {end}."))?;

        if finish < begin + start.len() {
            return Err(format!("Invalid managed block order for {start}."));
        }

        Ok(Some(&body[begin..finish + end.len()]))
    }

    pub(crate) fn without_report(body: &str) -> Result<String, String> {
        let Some(block) = Self::block(body, START_MARKER, END_MARKER)? else {
            return Ok(body.to_string());
        };

        Ok(body.replacen(block, "", 1))
    }

    pub(crate) fn inputs(body: &str) -> Result<String, String> {
        let normalized = body.replace("\r\n", "\n");
        let body = Self::without_report(&normalized)?;
        let body = crate::directives::NeutralizationPlan::restore_managed_rejections(&body)?;

        let input_block = Self::block(&body, Self::INPUT_START, Self::INPUT_END)?;
        let auto_closes = Self::block(&body, AUTO_CLOSES_START, AUTO_CLOSES_END)?;

        if !Self::generated(&body) {
            return Ok(body.trim().to_string());
        }

        let mut inputs = Vec::new();

        if let Some(block) = input_block {
            let content = block
                .strip_prefix(Self::INPUT_START)
                .and_then(|value| value.strip_suffix(Self::INPUT_END))
                .unwrap_or_default()
                .trim();

            if !content.is_empty() {
                inputs.push(content.to_string());
            }
        }

        if let Some(block) = auto_closes
            && !inputs.iter().any(|input| input.contains(block))
        {
            inputs.push(block.to_string());
        }

        for line in body.lines() {
            let line = line.trim();

            if line.to_ascii_lowercase().starts_with("directive decision:")
                && !inputs
                    .iter()
                    .any(|input| input.lines().any(|existing| existing.trim() == line))
            {
                inputs.push(line.to_string());
            }
        }

        Ok(inputs.join("\n\n"))
    }

    pub(crate) fn render_inputs(inputs: &str) -> String {
        if inputs.trim().is_empty() {
            return String::new();
        }

        format!(
            "{}\n{}\n{}",
            Self::INPUT_START,
            inputs.trim(),
            Self::INPUT_END,
        )
    }
}
