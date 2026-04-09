pub(crate) struct PullRequestDetails {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) state: String,
    pub(crate) base_ref_name: String,
    pub(crate) head_ref_name: String,
    pub(crate) author_login: String,
    pub(crate) mergeable: String,
    pub(crate) merge_state_status: String,
}
