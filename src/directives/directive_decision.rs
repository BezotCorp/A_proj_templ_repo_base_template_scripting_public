use crate::directives::AutomationKeywords;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

    pub(crate) fn from_keyword(keyword: AutomationKeywords) -> Self {
        match keyword {
            AutomationKeywords::Closes => Self::Close,
            AutomationKeywords::Reopen => Self::Reopen,
        }
    }
}
