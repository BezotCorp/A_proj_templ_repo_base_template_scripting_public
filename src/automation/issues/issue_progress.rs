use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct IssueProgress {
    open: BTreeSet<u64>,
    closed: BTreeSet<u64>,
    unavailable: BTreeSet<u64>,
}

impl IssueProgress {
    pub(crate) fn record(&mut self, number: u64, open: Option<bool>) {
        self.open.remove(&number);
        self.closed.remove(&number);
        self.unavailable.remove(&number);

        match open {
            Some(true) => {
                self.open.insert(number);
            }
            Some(false) => {
                self.closed.insert(number);
            }
            None => {
                self.unavailable.insert(number);
            }
        }
    }

    pub(crate) fn total(&self) -> usize {
        self.open.len() + self.closed.len() + self.unavailable.len()
    }

    pub(crate) fn open(&self) -> &BTreeSet<u64> {
        &self.open
    }

    pub(crate) fn closed(&self) -> &BTreeSet<u64> {
        &self.closed
    }

    pub(crate) fn unavailable(&self) -> &BTreeSet<u64> {
        &self.unavailable
    }

    pub(crate) fn complete(&self) -> bool {
        !self.closed.is_empty() && self.open.is_empty() && self.unavailable.is_empty()
    }

    pub(crate) fn percentage(&self) -> Option<usize> {
        let total = self.total();

        if total == 0 {
            return None;
        }

        Some(((self.closed.len() as u128 * 100) / total as u128) as usize)
    }

    pub(crate) fn summary(&self) -> String {
        let percentage = self
            .percentage()
            .map(|value| format!("{value}%"))
            .unwrap_or_else(|| "n/a".to_string());

        format!(
            "{}/{} closed ({percentage}), {} open, {} unavailable",
            self.closed.len(),
            self.total(),
            self.open.len(),
            self.unavailable.len(),
        )
    }
}
