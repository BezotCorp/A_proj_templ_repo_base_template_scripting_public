#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DecisionOrigin {
    ExplicitDirective,
    CommitAncestry,
    PreviouslyClosed,
    PreviouslyDoneInDev,
    PreviouslyOpen,
}

impl DecisionOrigin {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitDirective => "Explicit developer decision",
            Self::CommitAncestry => "Latest intention in commit ancestry",
            Self::PreviouslyClosed => "Issue initially closed",
            Self::PreviouslyDoneInDev => "Issue initially marked with the development status label",
            Self::PreviouslyOpen => "Issue initially open and pending",
        }
    }
}
