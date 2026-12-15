use crate::actions::ActionPlan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IssueTransition {
    Unchanged,
    MarkDone,
    RemoveDone,
    Reopen,
    ReopenAndRemoveDone,
}

impl IssueTransition {
    pub(crate) fn merged(is_open: bool, has_label: bool) -> Self {
        if is_open && !has_label {
            Self::MarkDone
        } else {
            Self::Unchanged
        }
    }

    pub(crate) fn development_status(
        is_open: bool,
        has_label: bool,
        required_information_missing: bool,
    ) -> Self {
        if required_information_missing {
            return Self::Unchanged;
        }

        Self::merged(is_open, has_label)
    }

    pub(crate) fn closed(is_open: bool, has_label: bool) -> Self {
        if !is_open && has_label {
            Self::RemoveDone
        } else {
            Self::Unchanged
        }
    }

    pub(crate) fn reopened(is_open: bool, has_label: bool) -> Self {
        match (is_open, has_label) {
            (true, false) => Self::Unchanged,
            (true, true) => Self::RemoveDone,
            (false, false) => Self::Reopen,
            (false, true) => Self::ReopenAndRemoveDone,
        }
    }

    pub(crate) fn schedule(self, plan: &mut ActionPlan, number: u64, label: &str) {
        match self {
            Self::Unchanged => {}
            Self::MarkDone => plan.add_issue_label(number, label),
            Self::RemoveDone => plan.remove_issue_label(number, label),
            Self::Reopen => plan.reopen_issue(number),
            Self::ReopenAndRemoveDone => {
                plan.reopen_issue(number);
                plan.remove_issue_label(number, label);
            }
        }
    }
}
