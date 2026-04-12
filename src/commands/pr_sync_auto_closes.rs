use std::collections::HashSet;

use crate::commands::{ManagedBodyBlock, PrSyncContext, PrSyncPlan, ReferenceNumber};
use crate::defaults;

pub(crate) struct PrSyncAutoCloses;

impl PrSyncAutoCloses {
    pub(crate) fn build_plan(context: &PrSyncContext) -> Result<PrSyncPlan, String> {
        let pr_author = context.author_login.as_str();
        if pr_author.is_empty() {
            return Ok(PrSyncPlan::new());
        }

        let already_closing = context
            .closing_refs()
            .iter()
            .map(ReferenceNumber::as_string)
            .collect::<HashSet<_>>();

        let mut closes_to_add = Vec::new();

        for issue in context.part_of_refs() {
            let issue_number = issue.as_string();
            if already_closing.contains(&issue_number) {
                continue;
            }

            let Some(snapshot) = context.issue_snapshot(&issue_number) else {
                continue;
            };
            let assignees = snapshot.assignees();
            if assignees.len() == 1 && assignees[0] == pr_author {
                closes_to_add.push(*issue);
            }
        }

        if closes_to_add.is_empty() {
            return Ok(PrSyncPlan::new());
        }

        let new_body = Self::build_body(&context.body, &closes_to_add);
        if new_body == context.body {
            return Ok(PrSyncPlan::new());
        }

        Ok(PrSyncPlan::new().with_body(new_body))
    }

    fn build_body(pr_body: &str, closes_to_add: &[ReferenceNumber]) -> String {
        let start = defaults::AUTO_CLOSES_START;
        let end = defaults::AUTO_CLOSES_END;
        let managed_block = format!(
            "{start}\n### Auto-managed Issue Closures\n{items}{end}",
            items = closes_to_add
                .iter()
                .map(|issue| format!("Closes {}\n", issue.show_number()))
                .collect::<String>(),
        );

        ManagedBodyBlock::replace(pr_body, start, end, &managed_block)
    }
}
