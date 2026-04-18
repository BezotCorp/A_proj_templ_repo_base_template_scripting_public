pub(crate) struct ParentCommentStats<'a> {
    total: usize,
    closed_count: usize,
    open_count: usize,
    open_lines: &'a str,
    parent_state: &'a str,
    strict_guard: bool,
}

impl<'a> ParentCommentStats<'a> {
    pub(crate) fn new(
        total: usize,
        closed_count: usize,
        open_count: usize,
        open_lines: &'a str,
        parent_state: &'a str,
        strict_guard: bool,
    ) -> Self {
        Self {
            total,
            closed_count,
            open_count,
            open_lines,
            parent_state,
            strict_guard,
        }
    }

    pub(crate) fn build_parent_comment(&self, parent: &str) -> String {
        let mut comment = format!(
            "<!-- parent-issue-status:{} -->\n{}\nParent: {}\n\n- Required children detected: {}\n- Closed: {}\n- Open: {}\n\n",
            parent,
            crate::defaults::PARENT_STATUS_TITLE,
            parent,
            self.total,
            self.closed_count,
            self.open_count
        );

        if self.open_count == 0 {
            comment.push_str(crate::defaults::ALL_CHILD_ISSUES_CLOSED_MESSAGE);
        } else {
            comment.push_str(crate::defaults::SOME_CHILD_ISSUES_STILL_OPEN_MESSAGE);
            comment.push_str(self.open_lines);
            if self.strict_guard && self.parent_state == "CLOSED" {
                comment.push_str(crate::defaults::GUARD_ACTION_PARENT_REOPENED_MESSAGE);
            }
        }

        comment
    }
}
