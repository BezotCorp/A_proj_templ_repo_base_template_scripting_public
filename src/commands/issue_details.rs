pub(crate) struct IssueDetails {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) state: String,
    pub(crate) labels: Vec<String>,
    pub(crate) assignees: Vec<String>,
}
