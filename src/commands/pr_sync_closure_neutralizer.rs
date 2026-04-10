use std::collections::HashMap;

use regex::Regex;

use crate::commands::{PrSyncContext, PrSyncPlan, ReferenceKind, ReferenceNumber};
use crate::defaults;

pub(crate) struct PrSyncClosureNeutralizer;

impl PrSyncClosureNeutralizer {
    pub(crate) fn build_plan(context: &PrSyncContext) -> Result<PrSyncPlan, String> {
        let marker = format!("<!-- closure-neutralizer:{} -->", context.pr_number);
        let original_body = context.body.clone();

        if original_body.trim().is_empty() {
            return Err(format!("Error: unable to read PR #{}.", context.pr_number));
        }

        let refs = Self::extract_closing_refs(&original_body)?;
        let mut updated_body = original_body.clone();
        let mut neutralized: HashMap<String, (&'static str, String)> = HashMap::new();

        for issue in refs {
            let issue_number = issue.as_string();
            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                updated_body = Self::unmark_closure_rejected(&updated_body, &issue.show_number())?;
                continue;
            };

            if snapshot.has_label(defaults::REQUIRED_MISSING_LABEL) {
                updated_body = Self::mark_closure_rejected(&updated_body, &issue.show_number())?;
                neutralized.insert(
                    issue.show_number(),
                    (
                        "Closes",
                        "label issue-required-missing is set on issue".to_string(),
                    ),
                );
            } else {
                updated_body = Self::unmark_closure_rejected(&updated_body, &issue.show_number())?;
            }
        }

        let comment_body = if neutralized.is_empty() {
            format!(
                "{marker}\n### Closure Neutralization Status\n\n✅ No non-compliant closure refs detected. No neutralization applied."
            )
        } else {
            let mut body = format!(
                "{marker}\n### Closure Neutralization Status\n\n⚠️ Non-compliant issue references were neutralized to prevent incorrect auto-close.\n\n"
            );

            let mut issues = neutralized.keys().cloned().collect::<Vec<_>>();
            issues.sort_by_key(|issue| {
                issue
                    .trim_start_matches(defaults::PREFIX_ISSUE_AND_PR)
                    .parse::<u64>()
                    .unwrap_or(0)
            });

            for issue in issues {
                if let Some((action, reason)) = neutralized.get(&issue) {
                    body.push_str(&format!("- {action} rejected {issue}: {reason}\n"));
                }
            }

            body.push_str(
                "\nHow to restore standard auto-close:\n- Fix issue required fields/title contract (if applicable).\n- Remove or adjust `Reopen #...` for issues that should close now.\n- Remove `rejected` from closure lines in PR body.",
            );
            body
        };

        Ok(PrSyncPlan::new()
            .with_body(updated_body)
            .with_comment_upsert(marker, comment_body))
    }

    fn extract_closing_refs(body: &str) -> Result<Vec<ReferenceNumber>, String> {
        let regex = crate::regex::ISSUE_REF_REGEX
            .as_ref()
            .map_err(|e| format!("regex compile error: {e}"))?;

        let mut seen = HashMap::new();

        for capture in regex.captures_iter(body) {
            let Some(number) = capture.get(3).map(|m| m.as_str()) else {
                continue;
            };
            seen.entry(number.to_string()).or_insert_with(|| {
                ReferenceNumber::parse(number).map(|r| r.with_kind(ReferenceKind::Issue))
            });
        }

        Ok(seen.into_values().flatten().collect())
    }

    fn mark_closure_rejected(body: &str, issue: &str) -> Result<String, String> {
        let pattern = Regex::new(&format!(
            r"(?i)\b(?P<kw>(?:closes|fixes))\b(?P<ws>\s+)(?P<rej>rejected\s+)?(?P<ref>[^\s]*{})\b",
            regex::escape(issue)
        ))
        .map_err(|e| format!("regex compile error: {e}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let kw = captures.name("kw").map(|m| m.as_str()).unwrap_or("Closes");
                let ws = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let rej = captures.name("rej").map(|m| m.as_str()).unwrap_or("");
                let ref_value = captures.name("ref").map(|m| m.as_str()).unwrap_or(issue);
                if rej.is_empty() {
                    format!("{kw}{ws}rejected {ref_value}")
                } else {
                    format!("{kw}{ws}{rej}{ref_value}")
                }
            })
            .to_string())
    }

    fn unmark_closure_rejected(body: &str, issue: &str) -> Result<String, String> {
        let pattern = Regex::new(&format!(
            r"(?i)\b(?P<kw>(?:closes|fixes))\b(?P<ws>\s+)rejected\s+(?P<ref>[^\s]*{})\b",
            regex::escape(issue)
        ))
        .map_err(|e| format!("regex compile error: {e}"))?;

        Ok(pattern
            .replace_all(body, |captures: &regex::Captures<'_>| {
                let kw = captures.name("kw").map(|m| m.as_str()).unwrap_or("Closes");
                let ws = captures.name("ws").map(|m| m.as_str()).unwrap_or(" ");
                let ref_value = captures.name("ref").map(|m| m.as_str()).unwrap_or(issue);
                format!("{kw}{ws}{ref_value}")
            })
            .to_string())
    }
}
