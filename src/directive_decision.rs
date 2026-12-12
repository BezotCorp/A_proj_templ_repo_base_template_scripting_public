use crate::automation_keywords::AutomationKeywords;
use crate::constants::LABEL_DONE_IN_DEV;
use crate::issue_record::IssueRecord;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum DirectiveDecision {
    Close,
    Reopen,
}

impl DirectiveDecision {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Reopen => "reopen",
        }
    }

    pub(crate) fn from_keyword(keyword: AutomationKeywords) -> Option<Self> {
        match keyword {
            AutomationKeywords::Closes => Some(Self::Close),
            AutomationKeywords::Reopen => Some(Self::Reopen),
            AutomationKeywords::CancelCloses => None,
        }
    }
    pub(crate) fn from_issue_state(issue: &IssueRecord) -> Self {
        let metadata = issue.metadata();
        if !metadata.is_open() || metadata.has_label(LABEL_DONE_IN_DEV) {
            Self::Reopen
        } else {
            Self::Close
        }
    }
}
