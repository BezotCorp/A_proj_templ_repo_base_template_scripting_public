use crate::commands::GitFileChange;

#[derive(Default)]
pub(crate) struct ChangeStatistics {
    files: usize,
    additions: u64,
    deletions: u64,
    binary_files: usize,
    renamed_files: usize,
}

impl ChangeStatistics {
    pub(crate) fn record(&mut self, change: &GitFileChange) {
        self.files += 1;

        if change.is_binary() {
            self.binary_files += 1;
        }

        if change.previous_path().is_some() {
            self.renamed_files += 1;
        }

        self.additions += change.additions().unwrap_or_default();
        self.deletions += change.deletions().unwrap_or_default();
    }

    pub(crate) fn files(&self) -> usize {
        self.files
    }

    pub(crate) fn additions(&self) -> u64 {
        self.additions
    }

    pub(crate) fn deletions(&self) -> u64 {
        self.deletions
    }

    pub(crate) fn binary_files(&self) -> usize {
        self.binary_files
    }

    pub(crate) fn renamed_files(&self) -> usize {
        self.renamed_files
    }

    pub(crate) fn render_row(&self, label: &str) -> String {
        format!(
            "| {label} | {} | +{} | -{} | {} |",
            self.files(),
            self.additions(),
            self.deletions(),
            self.binary_files(),
        )
    }
}
