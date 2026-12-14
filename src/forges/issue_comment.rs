use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct IssueComment {
    id: u64,
    body: String,
}

impl IssueComment {
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn contains_marker(&self, marker: &str) -> bool {
        self.body.contains(marker)
    }
}
