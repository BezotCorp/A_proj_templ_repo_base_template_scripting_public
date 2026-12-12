#[derive(Clone, Copy)]
pub(crate) enum DecisionOrigin {
    ExplicitDirective,
    IssueState,
    InferredFromLatestDirective,
}

impl DecisionOrigin {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitDirective => "explicit directive",
            Self::IssueState => "issue state",
            Self::InferredFromLatestDirective => "inferred from latest directive",
        }
    }
}
