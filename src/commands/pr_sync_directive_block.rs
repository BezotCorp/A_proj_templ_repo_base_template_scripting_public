use crate::commands::{DirectiveConflict, DirectiveResolution};
use crate::defaults;

pub(crate) struct PrSyncDirectiveBlock;

impl PrSyncDirectiveBlock {
    pub(crate) fn render(
        resolved: &[DirectiveResolution],
        unresolved: &[DirectiveConflict],
    ) -> String {
        if resolved.is_empty() && unresolved.is_empty() {
            return String::new();
        }

        let mut lines = vec![
            defaults::START_MARKER.to_string(),
            "### Issue Directive Decisions".to_string(),
        ];

        if !resolved.is_empty() {
            lines.push(String::new());
            lines.push("Resolved decisions:".to_string());
            for entry in resolved {
                lines.push(format!(
                    "- {} => {} ({})",
                    entry.issue,
                    entry.decision.as_str(),
                    entry.origin.as_str()
                ));
            }
        }

        if !unresolved.is_empty() {
            lines.push(String::new());
            lines.push("❌ Unresolved conflicts (merge blocked):".to_string());
            for entry in unresolved {
                lines.push(format!("- {}: {}", entry.issue, entry.reason));
            }
            lines.push(String::new());
            lines.push("Required decision format:".to_string());
            lines.push("- `Directive Decision: #<issue> => close`".to_string());
            lines.push("- `Directive Decision: #<issue> => reopen`".to_string());
        }

        lines.push(defaults::END_MARKER.to_string());
        lines.join("\n")
    }
}
