#[derive(Clone, Copy)]
pub(crate) enum DataSource {
    ExplicitDirective,
    IssueState,
    InferredFromLatestDirective,
}

impl DataSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitDirective => "explicit directive",
            Self::IssueState => "issue state",
            Self::InferredFromLatestDirective => "inferred from latest directive",
        }
    }
}
