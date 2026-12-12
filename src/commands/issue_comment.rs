use serde::Deserialize;

#[derive(Deserialize)]
pub(in crate::commands) struct IssueComment {
    id: u64,
    body: String,
}

impl IssueComment {
    pub(in crate::commands) fn id(&self) -> u64 {
        self.id
    }

    pub(in crate::commands) fn contains_marker(&self, marker: &str) -> bool {
        self.body.contains(marker)
    }
}
