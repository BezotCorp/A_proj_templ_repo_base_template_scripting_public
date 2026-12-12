use std::collections::BTreeMap;

/// Files of a branch, all read from one single revision.
pub(crate) struct Snapshot {
    revision: Option<String>,
    files: BTreeMap<String, String>,
}

impl Snapshot {
    pub(crate) fn new(revision: Option<String>, files: BTreeMap<String, String>) -> Self {
        Self { revision, files }
    }

    /// Revision all the files were read from; `None` when the branch does not exist yet.
    pub(crate) fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }

    pub(crate) fn file(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }
}
